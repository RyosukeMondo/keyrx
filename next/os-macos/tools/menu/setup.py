"""Install the per-user Mac menu, keeping the service and its settings separate."""
import argparse
import fcntl
import hashlib
import json
import os
from pathlib import Path
import plistlib
import shutil
import signal
import socket
import subprocess
import tempfile
import time

HERE = Path(__file__).resolve().parent
SERVICE_ID = "org.keyrx.service"
MENU_ID = "local.keyrx.jis.menu"
MENU = "KeyRx Menu.app"
SERVICE = "keyrx service.app"
PROFILE = "dvorak_jis_layers.toml"


def checked(*args):
    return subprocess.run(args, check=True, text=True, stdout=subprocess.PIPE).stdout


def signature(app, identifier):
    info = plistlib.loads((app / "Contents/Info.plist").read_bytes())
    name = "keyrx" if identifier == SERVICE_ID else "KeyRxMenu"
    if info["CFBundleIdentifier"] != identifier or info["CFBundleExecutable"] != name:
        raise ValueError("Unexpected app identity: " + str(app))
    checked("/usr/bin/codesign", "--verify", "--strict", "-R=identifier \"" + identifier + "\"", app)
    result = subprocess.run(["/usr/bin/codesign", "-dv", "--verbose=4", app],
                            text=True, stderr=subprocess.PIPE, check=True)
    return next(s.split("=", 1)[1] for s in result.stderr.splitlines() if s.startswith("CDHash="))


def require_same_signer(installed, candidate):
    # Never silently downgrade a developer signature (including to ad hoc).
    # Check the existing designated requirement, not its per-build CDHash.
    info = subprocess.run(["/usr/bin/codesign", "-d", "-r-", installed],
                          capture_output=True, text=True, check=True)
    requirement = next((line.split(" => ", 1)[1] for line in (info.stdout + info.stderr).splitlines()
                        if line.lstrip("# ").startswith("designated => ")), None)
    if not requirement:
        raise ValueError("Could not determine the installed service identity")
    if not requirement.startswith("cdhash "):
        checked("/usr/bin/codesign", "--verify", "--strict", "-R=" + requirement, candidate)


def pids(app, name):
    exe = str(app / "Contents/MacOS" / name)
    table = checked("/bin/ps", "-axo", "pid=,comm=")
    return {int(pid) for row in table.splitlines() if row.strip()
            for pid, _, path in [row.strip().partition(" ")] if path.strip() == exe}


def close_menu(app):
    # Never match a basename or the service process.
    for pid in pids(app, "KeyRxMenu"):
        if pid in pids(app, "KeyRxMenu"):
            os.kill(pid, signal.SIGTERM)
    for _ in range(40):
        if not pids(app, "KeyRxMenu"):
            return
        time.sleep(0.1)
    raise RuntimeError("Please quit KeyRx Menu")


def show_menu(app):
    if not pids(app, "KeyRxMenu"):
        checked("/usr/bin/open", "-g", app)
    for _ in range(40):
        if len(pids(app, "KeyRxMenu")) == 1:
            time.sleep(1)
            if len(pids(app, "KeyRxMenu")) == 1:
                return
        time.sleep(0.15)
    raise RuntimeError("Menu did not start")


VIEWER = Path("Contents/Helpers/keyrx-view")
BUILT = HERE.parents[2] / "app/view-server/target/release/keyrx-view"


def viewer(menu):
    # New builds contain the shared UI. A repeat install may also keep the
    # helper in the existing verified menu, with no compiler or server running.
    source = BUILT if BUILT.is_file() else menu / VIEWER
    if not source.is_file() or (source == menu / VIEWER and (menu / "Contents/Resources/editor.py").exists()):
        raise ValueError("Build keyrx-view first as described in README.ja.md")
    checked("/usr/bin/codesign", "--verify", "--strict", source)
    return source.read_bytes()


RESOURCES = [HERE.parents[2] / "settings/menu.json"]


def build_menu(out, helper, *, isolated=False, driver=False):
    if driver and not isolated:
        raise ValueError("Browser driver is only for isolated fixtures")
    if isolated and MENU_ID == "local.keyrx.jis.menu":
        raise ValueError("Use a separate test bundle identifier")
    info = dict(CFBundleName="KeyRx Menu", CFBundleIdentifier=MENU_ID,
                CFBundleExecutable="KeyRxMenu", CFBundlePackageType="APPL",
                LSUIElement=True, CFBundleVersion="4", CFBundleShortVersionString="1.0",
                LSMinimumSystemVersion="13.0")
    binary = out / "Contents/MacOS/KeyRxMenu"
    binary.parent.mkdir(parents=True)
    (out / "Contents/Info.plist").write_bytes(plistlib.dumps(info))
    (out / VIEWER).parent.mkdir()
    (out / VIEWER).write_bytes(helper)
    (out / VIEWER).chmod(0o700)
    resources = out / "Contents/Resources"
    resources.mkdir()
    for file in RESOURCES:
        shutil.copyfile(file, resources / file.name)
    arch = os.uname().machine
    checked("/usr/bin/swiftc", "-swift-version", "5", "-target", arch + "-apple-macos13.0",
            *(["-D", "ISOLATED"] if isolated else []),
            *(["-D", "EDITOR_TEST"] if driver else []),
            HERE / "Menu.swift", HERE / "main.swift", "-o", binary)
    checked("/usr/bin/codesign", "--force", "--sign", "-", "--identifier", MENU_ID, out)
    signature(out, MENU_ID)


def login_plist(app):
    # Only a login should auto-start a previously enabled device. No KeepAlive.
    return plistlib.dumps(dict(Label=MENU_ID, LimitLoadToSessionType="Aqua", RunAtLoad=True,
                                ProgramArguments=["/usr/bin/open", "-g", str(app), "--args", "--login"]))


def wrapper(action):
    launch = '/usr/bin/open -g "$here/KeyRx Menu.app"\n' if action == "start" else ""
    return ('#!/bin/sh\nset -eu\nhere=$(cd "$(dirname "$0")" && pwd)\n' + launch +
            'exec /usr/bin/python3 -I "$here/control.py" ' + action + '\n').encode()


def first_profile(home, expected):
    """Select only the example this setup just installed, never an existing profile."""
    state = home / ".local/state/keyrx-next"
    path = home / ".config/keyrx-next/profiles" / PROFILE
    if path.is_symlink() or path.read_bytes() != expected or (state / "kept.json").exists():
        raise RuntimeError("Settings changed; use the K menu to review them.")
    endpoint = state / "control.sock"
    info = endpoint.lstat()
    if endpoint.resolve() != endpoint or info.st_uid != os.getuid() or info.st_mode & 0o077:
        raise RuntimeError("Unexpected service endpoint")
    with socket.socket(socket.AF_UNIX) as client:
        client.settimeout(6)
        client.connect(str(endpoint))
        # A null generation is refused once a profile is already running.
        request = dict(v=1, id=1, ask="reload", file=PROFILE, expected=None, loaded_ms=None)
        client.sendall(json.dumps(request).encode() + b"\n")
        with client.makefile("rb") as reader:
            reply = json.loads(reader.readline(8192))
        if reply.get("id") != 1 or reply.get("ok", {}).get("is") != "done":
            raise RuntimeError("Could not select the example. Check K before proceeding.")


def install(home, stage, device, source=None, replace=False):
    apps = home / "Applications"
    tools = apps / "KeyRx JIS"
    menu = tools / MENU
    service = apps / SERVICE
    agent = home / "Library/LaunchAgents" / (MENU_ID + ".plist")
    profile = home / ".config/keyrx-next/profiles" / PROFILE
    config = tools / "device.json"
    if not device and config.exists():
        device = json.loads(config.read_text())["device"]
    if not device or not device.strip():
        raise ValueError('Specify --device "exact name from keyrx devices"')
    if config.exists() and json.loads(config.read_text())["device"] != device:
        raise ValueError("Existing device selection differs. Keep it or review device.json first")
    if agent.exists() and plistlib.loads(agent.read_bytes()).get("Label") != MENU_ID:
        raise ValueError("Unrelated LaunchAgent at " + str(agent))

    current = signature(menu, MENU_ID) if menu.exists() else None
    helper = viewer(menu)
    changes = {}
    old = signature(service, SERVICE_ID) if service.exists() else None
    if not old and not source:
        checked("/bin/sh", HERE.parent / "bundle.sh", stage)
        source = stage / SERVICE
    if source:
        new = signature(source, SERVICE_ID)
        if old != new:
            if old:
                require_same_signer(service, source)
                print("Accessibility may ask you to enable keyrx service.", flush=True)
                if not replace or pids(service, "keyrx"):
                    raise ValueError("Keep the installed service or stop it first and use --replace-service")
            changes[service] = source
    if old and service not in changes:
        print("Keeping service without re-signing:", old)
    if not profile.exists():
        changes[profile] = (HERE.parents[3] / "examples" / PROFILE).read_bytes()

    digest = hashlib.sha256(helper)
    for file in ("Menu.swift", "main.swift", "setup.py"):
        digest.update((HERE / file).read_bytes())
    for file in RESOURCES:
        digest.update(file.read_bytes())
    receipt = tools / ".menu-build"
    if not current or not receipt.exists() or receipt.read_text() != digest.hexdigest() + " " + current:
        build_menu(stage / MENU, helper)
        changes[menu] = stage / MENU
        changes[receipt] = (digest.hexdigest() + " " + signature(stage / MENU, MENU_ID)).encode()
    for action in ("Start", "Status", "Stop"):
        changes[tools / (action + ".command")] = wrapper(action.lower())
    changes[tools / "control.py"] = (HERE / "control.py").read_bytes()
    changes[tools / "README.txt"] = (HERE / "README.ja.md").read_bytes()
    changes[config] = json.dumps({"device": device}, ensure_ascii=False).encode()
    changes[agent] = login_plist(menu)
    changes = {path: data for path, data in changes.items()
               if not isinstance(data, bytes) or not path.exists() or path.read_bytes() != data
               or (path.suffix == ".command" and not os.access(path, os.X_OK))}
    if not changes:
        show_menu(menu)
        return None

    # Build and validate everything before touching an existing installation.
    for i, (path, data) in enumerate(changes.items()):
        if path.is_symlink():
            raise ValueError("Refusing to replace link: " + str(path))
        dest = stage / ("new-" + str(i))
        if isinstance(data, bytes):
            dest.write_bytes(data)
            dest.chmod(0o700 if path.suffix == ".command" else 0o600)
        else:
            checked("/usr/bin/ditto", data, dest)
            signature(dest, SERVICE_ID if path == service else MENU_ID)
    backups = home / ".local/state/keyrx-menu/backups"
    backups.mkdir(parents=True, exist_ok=True)
    backup = Path(tempfile.mkdtemp(dir=backups, prefix=time.strftime("%Y%m%d-%H%M%S-")))
    print("Backup:", backup, flush=True)
    # Keep prior bundles outside Launch Services discovery.
    manifest = []
    for i, path in enumerate(changes):
        rel = str(path.relative_to(home))
        manifest.append(dict(path=rel, existed=path.exists()))
        if path.exists():
            flags = ["--keepParent"] if path.is_dir() else []
            archive = backup / f"{i}.zip"
            checked("/usr/bin/ditto", "-c", "-k", *flags, path, archive)
            checked("/usr/bin/unzip", "-tq", archive)
    (backup / "manifest.json").write_text(json.dumps(manifest, indent=2))
    if service in changes and pids(service, "keyrx"):
        raise RuntimeError("Service started during setup; aborting")
    running = bool(pids(menu, "KeyRxMenu"))
    applied = []
    try:
        if menu in changes and running:
            close_menu(menu)
        for i, path in enumerate(changes):
            path.parent.mkdir(parents=True, exist_ok=True)
            if path.exists():
                path.rename(stage / f"old-{i}")
            applied.append((i, path))
            (stage / f"new-{i}").rename(path)
        signature(menu, MENU_ID)
        signature(service, SERVICE_ID)
        show_menu(menu)
    except BaseException:
        if menu in changes:
            close_menu(menu)
        for i, path in reversed(applied):
            if path.exists():
                path.rename(stage / f"failed-{i}")
            if (stage / f"old-{i}").exists():
                (stage / f"old-{i}").rename(path)
        if running and menu in changes:
            show_menu(menu)
        raise
    return backup


if __name__ == "__main__":
    os.umask(0o077)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--device", help="Keyboard name, required on first install")
    parser.add_argument("--service", type=Path, help="Already signed, trusted keyrx service.app")
    parser.add_argument("--replace-service", action="store_true")
    args = parser.parse_args()
    home = Path.home()
    if os.getuid() == 0 or Path("/dev/console").stat().st_uid != os.getuid():
        parser.error("Run as the signed-in Mac user, without sudo")
    folder = home / "Applications/KeyRx JIS"
    folder.mkdir(parents=True, exist_ok=True)
    first = (not (home / "Applications" / SERVICE).exists()
             and not (home / ".config/keyrx-next/profiles" / PROFILE).exists()
             and not (home / ".local/state/keyrx-next/kept.json").exists())
    with (folder / ".control.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        with tempfile.TemporaryDirectory(dir=folder) as temp:
            install(home, Path(temp), args.device, args.service, args.replace_service)
    if first and not os.path.lexists(folder / ".manual-stop"):
        checked("/usr/bin/python3", "-I", folder / "control.py", "login")
        first_profile(home, (HERE.parents[3] / "examples" / PROFILE).read_bytes())
    print("Menu ready:", folder)
