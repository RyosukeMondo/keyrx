"""KeyRx Menu controls. A login may start the configured device unless the owner stopped it."""
import fcntl
import json
import os
from pathlib import Path
import plistlib
import subprocess
import sys
import tempfile
import time

TOOLS = Path(__file__).resolve().parent
APP = Path.home() / "Applications/keyrx service.app"
EXE = APP / "Contents/MacOS/keyrx"
STATE = Path.home() / ".local/state/keyrx-next"
PROFILES = Path.home() / ".config/keyrx-next/profiles"
PROFILE = "dvorak_jis_layers"
OPTIONS = ["--socket", str(STATE / "control.sock"), "--state", str(STATE),
           "--profiles", str(PROFILES)]


def cli(*args):
    return subprocess.run([EXE, *OPTIONS, *args], check=True, timeout=6)


def status():
    result = subprocess.run([EXE, *OPTIONS, "--json", "status"],
                            stdout=subprocess.PIPE, timeout=5)
    reply = json.loads(result.stdout)
    if reply.get("error", {}).get("kind") == "no_service" and not processes():
        return None
    return reply["ok"]


def processes():
    listing = subprocess.check_output(["/bin/ps", "-axo", "pid=,comm="], text=True)
    return {int(pid) for line in listing.splitlines() if line.strip()
            for pid, _, name in [line.strip().partition(" ")] if name.strip() == str(EXE)}


def idle():
    # Aggregate HID inactivity only. Never read events, key codes or text.
    output = subprocess.check_output(["/usr/sbin/ioreg", "-a", "-r", "-c", "IOHIDSystem",
                                      "-d", "1"], timeout=3)
    rows = plistlib.loads(output)
    return bool(rows) and all(r.get("HIDIdleTime", 0) >= 3_000_000_000 for r in rows)


def can_retry(s, device):
    if not s or s["mode"] != "remapping" or s["keyboards_held"] != 0:
        return False
    targets = [b for b in s["keyboards"] if b["state"] != "not_chosen"]
    rules = s.get("running")
    return (len(targets) == 1 and targets[0]["name"] == device
            and targets[0]["state"] == "failed"
            and "Accessibility" in (targets[0].get("problem") or "")
            and s["session"] == "present" and not s["recording"]
            and not s.get("record_seconds_left") and not s.get("stuck_keys")
            and not s.get("keys_hidden_by") and not s.get("other_remappers")
            and not s["crashes_in_a_row"] and bool(rules) and not rules["on_trial"])


def launch(device):
    if processes() or status() is not None:
        raise RuntimeError("Service already running")
    subprocess.run(["/usr/bin/open", "-g", APP, "--args", *OPTIONS,
                    "run", "--device", device], check=True, timeout=5)
    for _ in range(40):
        time.sleep(0.2)
        try:
            if status() is not None:
                return
        except KeyError:  # Process exists but its control socket is not ready.
            continue
    raise RuntimeError("Service did not answer. Check Status.command")


def cancellation():
    path = TOOLS / ".stop-request"
    return path.read_bytes() if path.exists() else None


def freshly_allowed():
    # A direct subprocess can be attributed to the menu or terminal. Use a
    # separate Launch Services instance of the service, without activating it.
    # Older builds do not understand the flag and cannot authorize a retry.
    with tempfile.TemporaryDirectory() as tmp:
        reply = Path(tmp) / "status"
        reply.touch(mode=0o600)
        result = subprocess.run(
            ["/usr/bin/open", "-n", "-g", "-W", "--stdout", reply,
             "--stderr", "/dev/null", APP, "--args", "--accessibility-status"],
            stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL, timeout=8)
        return result.returncode == 0 and reply.read_bytes() == b"allowed\n"


def retry(device):
    # A second snapshot prevents a stale decision from resuming a stopped
    # or changed service. Never issue a retry against a working keyboard.
    token = cancellation()
    before = status()
    pids = processes()
    if not pids or not can_retry(before, device):
        raise RuntimeError("Not waiting for permission")
    if (len(pids) != 2 or before.get("profile") != PROFILE or not idle()
            or not freshly_allowed()):
        return
    now = status()
    if (not can_retry(now, device) or before["running"] != now["running"]
            or processes() != pids or not idle() or cancellation() != token):
        raise RuntimeError("Busy or state changed. No restart")
    if now.get("profile") != PROFILE or before["keyboards"] != now["keyboards"]:
        return
    # Latch even a failed stop/start; later polls must not cause a loop.
    print("attempted", flush=True)
    cli("stop")
    for _ in range(30):
        if not processes():
            if cancellation() != token:
                return
            launch(device)
            return
        time.sleep(0.1)
    raise RuntimeError("Could not stop cleanly. No second start")


def request_access(device):
    # Launch Services, not a child of Terminal or K, must own the request.
    # No keyboard capture, session change or TCC interaction from this script.
    if not can_retry(status(), device) or freshly_allowed():
        return
    subprocess.run(["/usr/bin/open", "-n", "-g", "-W", APP, "--args",
                    "--request-accessibility"], check=True, timeout=8)
    print("requested", flush=True)


def remember(enabled):
    marker = TOOLS / ".manual-stop"
    if enabled:
        marker.unlink(missing_ok=True)
    else:
        if not os.path.lexists(marker):
            marker.touch(mode=0o600, exist_ok=False)


def control(action, device):
    if action == "login":
        if not os.path.lexists(TOOLS / ".manual-stop") and not processes() and status() is None:
            launch(device)
    elif action == "remember":
        current = status()
        if current and current["mode"] in ("paused", "emergency"):
            remember(False)
        elif current and current["mode"] == "remapping" and current["keyboards_held"]:
            remember(True)
    elif action == "request":
        request_access(device)
    elif action == "stop":
        if status() is not None:
            cli("stop")
    elif action == "after-grant":
        retry(device)
    elif action in ("pause", "resume"):
        s = status()
        if not s or (action == "pause" and s["mode"] != "remapping"):
            raise RuntimeError("State changed")
        if action == "resume" and (s["mode"] != "paused" or s.get("other_remappers")
                                   or s.get("stuck_keys") or s["session"] != "present"):
            raise RuntimeError("Resume blocked")
        cli(action)
    elif action == "start":
        if status() is None:
            launch(device)
        return status()["mode"] == "no_profile"
    else:
        raise RuntimeError("Unknown action")


def main(action):
    if action == "status":
        cli("status")
        cli("devices")
        return
    if action == "stop":
        (TOOLS / ".stop-request").write_bytes(os.urandom(16))
    with (TOOLS / ".control.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX if action == "stop" else fcntl.LOCK_EX | fcntl.LOCK_NB)
        device = json.loads((TOOLS / "device.json").read_text())["device"]
        if action in ("pause", "stop"):
            remember(False)
        needs_profile = control(action, device)
        if action in ("start", "resume"):
            remember(True)
    # Stop must remain available while the interactive trial is pending.
    if needs_profile and sys.stdin.isatty():
        cli("profiles", "check", PROFILE)
        print("15秒以内に y と Enter で保存します。変換中は刻印6とBです。")
        subprocess.run([EXE, *OPTIONS, "profiles", "use", PROFILE], check=True)


if __name__ == "__main__":
    try:
        main(sys.argv[1])
    except (OSError, KeyError, ValueError, RuntimeError, subprocess.SubprocessError) as e:
        sys.exit(str(e))
