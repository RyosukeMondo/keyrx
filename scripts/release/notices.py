"""Licence list and SBOM of what is linked into the released programs.

The list comes from the real dependency tree (`cargo tree`, one target, normal
dependencies, no proc-macros), the texts from the crates' own folders. A crate
that ships no text gets the standard one from the Rust toolchain; if there is
none either, this fails. The window also holds the engine as WebAssembly (the
crate `--web`) and the npm packages that npm_list.py found in its pages. So does
a product named `package:program:view`, with its own list (`--view-npm`).
"""
import argparse
import hashlib
import json
import re
import subprocess
import sys
import uuid
from pathlib import Path

TEXT_NAMES = ("LICEN", "COPYING", "NOTICE", "UNLICENSE", "COPYRIGHT")
OWN = "AGPL-3.0-or-later"


def run(*command, cwd):
    return subprocess.run(command, cwd=cwd, check=True, capture_output=True, text=True).stdout


def linked(repo, package, target, *extra):
    """(name, version) of the crates linked into `package`, itself included."""
    tree = run("cargo", "tree", "--locked", "-p", package, "--target", target, *extra,
               "-e", "normal,no-proc-macro", "--prefix", "none", "--format", "{p}", cwd=repo)
    pairs = set()
    for line in tree.splitlines():
        parts = line.split()
        if len(parts) >= 2:
            pairs.add((parts[0], parts[1].removeprefix("v")))
    return sorted(pairs)


def standard_texts(expression, licenses_dir, crate):
    texts = []
    for name in re.findall(r"[A-Za-z0-9.+-]+", expression or ""):
        if name in ("OR", "AND", "WITH"):
            continue
        path = licenses_dir / f"{name}.txt"
        if path.is_file():
            texts.append((f"{name} (standard text; the crate ships no file)", path.read_text()))
    if not texts:
        sys.exit(f"error: no licence text for {crate} ({expression})")
    return texts


def texts_of(meta, licenses_dir):
    folder = Path(meta["manifest_path"]).parent
    found = sorted(p for p in folder.iterdir()
                   if p.is_file() and p.name.upper().startswith(TEXT_NAMES))
    if found:
        return [(p.name, p.read_text(errors="replace")) for p in found]
    # A text of our own keeping, from the crate's repository (license-texts/).
    kept = Path(__file__).parent / "license-texts" / f"{meta['name']}.LICENSE"
    if kept.is_file():
        return [("licence text of its repository", kept.read_text())]
    crate = f"{meta['name']} {meta['version']}"
    return standard_texts(meta.get("license"), licenses_dir, crate)


def npm_packages(npm):
    """Those of all programs, each once."""
    return list({(p["name"], p["version"]): p for packages in npm.values() for p in packages}.values())


def document(per_program, crates, licenses_dir, target, npm):
    out = ["Third-party software in the keyrx programs of this package",
           f"Built for {target}.", ""]
    for program, names in per_program.items():
        out.append(f"{program} contains, besides keyrx itself ({OWN}, file LICENSE):")
        for key in names:
            meta = crates[key]
            out.append(f"  {key[0]} {key[1]}  -  {meta.get('license') or 'see text'}")
        for package in npm.get(program, []):
            out.append(f"  npm {package['name']} {package['version']}  -  {package['license']}")
        out.append("  the Rust standard library  -  MIT OR Apache-2.0 (and RUST-STD-COPYRIGHT.html)")
        out.append("")
    if "windows" in target:
        out += ["The Microsoft C runtime is linked in (Microsoft's redistributable terms).", ""]
    # One copy of every text, with the crates it belongs to.
    by_text = {}
    for key in sorted({k for names in per_program.values() for k in names}):
        meta = crates[key]
        for title, text in texts_of(meta, licenses_dir):
            entry = by_text.setdefault(text.strip(), [])
            authors = ", ".join(meta.get("authors") or [])
            entry.append(f"{key[0]} {key[1]} - {title}" + (f" - {authors}" if authors else ""))
    for package in npm_packages(npm):
        for title, text in package["texts"]:
            users = by_text.setdefault(text.strip(), [])
            users.append(f"npm {package['name']} {package['version']} - {title}")
    for name in ("MIT", "Apache-2.0"):
        text = (licenses_dir / f"{name}.txt").read_text().strip()
        by_text.setdefault(text, []).append(f"Rust standard library - {name}")
    for text, users in by_text.items():
        out += ["=" * 78, *users, "-" * 78, text, ""]
    return "\n".join(out)


def sbom(per_program, crates, version, commit, target, npm):
    components = []
    for key in sorted({k for names in per_program.values() for k in names}):
        meta = crates[key]
        component = {"type": "library", "name": key[0], "version": key[1],
                     "purl": f"pkg:cargo/{key[0]}@{key[1]}"}
        if meta.get("license"):
            expression = meta["license"].replace("/", " OR ")
            component["licenses"] = [{"expression": expression}]
        components.append(component)
    for package in npm_packages(npm):
        component = {"type": "library", "name": package["name"], "version": package["version"],
                     "purl": f"pkg:npm/{package['name'].replace('@', '%40')}@{package['version']}"}
        if package["license"]:
            component["licenses"] = [{"expression": package["license"]}]
        components.append(component)
    serial = uuid.uuid5(uuid.NAMESPACE_URL, f"keyrx/{commit}/{target}")
    application = {"type": "application", "name": "keyrx", "version": version,
                   "licenses": [{"expression": OWN}]}
    return {"bomFormat": "CycloneDX", "specVersion": "1.5", "version": 1,
            "serialNumber": f"urn:uuid:{serial}",
            "metadata": {"component": application,
                         "properties": [{"name": "keyrx:commit", "value": commit},
                                        {"name": "keyrx:target", "value": target}]},
            "components": components}


def metadata(repo, *extra):
    text = run("cargo", "metadata", "--format-version", "1", "--locked", *extra, cwd=repo)
    return {(p["name"], p["version"]): p for p in json.loads(text)["packages"]}


def arguments():
    args = argparse.ArgumentParser()
    for name in ("repo", "target", "version", "commit", "notices", "sbom"):
        args.add_argument(f"--{name}", required=True)
    args.add_argument("--manifest", help="of the workspace the products are in")
    args.add_argument("--web", help="a crate of the root workspace also built as WebAssembly")
    args.add_argument("--npm", help="npm.json of npm_list.py")
    args.add_argument("--view-npm", help="the same of the settings page")
    args.add_argument("product", nargs="+", help="package:program[:view]")
    return args.parse_args()


def main():
    a = arguments()
    repo = Path(a.repo)
    sysroot = Path(run("rustc", "--print", "sysroot", cwd=repo).strip())
    licenses_dir = sysroot / "share/doc/rust/licenses"
    if not licenses_dir.is_dir():
        sys.exit(f"error: the toolchain has no licence texts in {licenses_dir}")
    manifest = ["--manifest-path", a.manifest] if a.manifest else []
    crates = metadata(repo, *manifest)
    web = []
    if a.web:
        crates.update(metadata(repo))
        for features in ([], ["--features", "scripts"]):
            web += linked(repo, a.web, "wasm32-unknown-unknown", *features)
    per_program, npm = {}, {}
    for product in a.product:
        package, program, *view = product.split(":")
        features = ["--features", "viewer"] if view else []
        names = set(linked(repo, package, a.target, *features, *manifest)) | set(web)
        if view:
            names |= set(linked(repo, "keyrx-web", "wasm32-unknown-unknown"))
            npm[program] = json.loads(Path(a.view_npm).read_text())
        # Our own crates are covered by LICENSE.
        per_program[program] = sorted(k for k in names if crates[k]["source"] is not None)
        if a.npm:
            npm[program] = json.loads(Path(a.npm).read_text())
    Path(a.notices).write_text(document(per_program, crates, licenses_dir, a.target, npm))
    bom = sbom(per_program, crates, a.version, a.commit, a.target, npm)
    Path(a.sbom).write_text(json.dumps(bom, indent=1, sort_keys=True) + "\n")
    count = len({k for names in per_program.values() for k in names})
    pages = len({p["name"] for packages in npm.values() for p in packages})
    digest = hashlib.sha256(Path(a.notices).read_bytes()).hexdigest()[:12]
    print(f"licence list: {count} third-party crates, {pages} npm packages, {digest}")


main()
