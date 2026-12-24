"""Licence list and SBOM of what is linked into the released programs.

The list comes from the real dependency tree (`cargo tree`, one target, normal
dependencies, no proc-macros), the texts from the crates' own folders. A crate
that ships no text gets the standard one from the Rust toolchain; if there is
none either, this fails.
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


def linked(repo, package, target):
    """(name, version) of the crates linked into `package`, itself included."""
    tree = run("cargo", "tree", "--locked", "-p", package, "--target", target,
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
    crate = f"{meta['name']} {meta['version']}"
    return standard_texts(meta.get("license"), licenses_dir, crate)


def document(per_program, crates, licenses_dir, target):
    out = ["Third-party software in the keyrx programs of this package",
           f"Built for {target}.", ""]
    for program, names in per_program.items():
        out.append(f"{program} contains, besides keyrx itself ({OWN}, file LICENSE):")
        for key in names:
            meta = crates[key]
            out.append(f"  {key[0]} {key[1]}  -  {meta.get('license') or 'see text'}")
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
    for name in ("MIT", "Apache-2.0"):
        text = (licenses_dir / f"{name}.txt").read_text().strip()
        by_text.setdefault(text, []).append(f"Rust standard library - {name}")
    for text, users in by_text.items():
        out += ["=" * 78, *users, "-" * 78, text, ""]
    return "\n".join(out)


def sbom(per_program, crates, version, commit, target):
    components = []
    for key in sorted({k for names in per_program.values() for k in names}):
        meta = crates[key]
        component = {"type": "library", "name": key[0], "version": key[1],
                     "purl": f"pkg:cargo/{key[0]}@{key[1]}"}
        if meta.get("license"):
            expression = meta["license"].replace("/", " OR ")
            component["licenses"] = [{"expression": expression}]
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


def main():
    args = argparse.ArgumentParser()
    for name in ("repo", "target", "version", "commit", "notices", "sbom"):
        args.add_argument(f"--{name}", required=True)
    args.add_argument("product", nargs="+", help="package:program")
    a = args.parse_args()
    repo = Path(a.repo)
    sysroot = Path(run("rustc", "--print", "sysroot", cwd=repo).strip())
    licenses_dir = sysroot / "share/doc/rust/licenses"
    if not licenses_dir.is_dir():
        sys.exit(f"error: the toolchain has no licence texts in {licenses_dir}")
    meta = json.loads(run("cargo", "metadata", "--format-version", "1", "--locked", cwd=repo))
    crates = {(p["name"], p["version"]): p for p in meta["packages"]}
    per_program = {}
    for product in a.product:
        package, program = product.split(":")
        # Our own crates are covered by LICENSE.
        per_program[program] = [k for k in linked(repo, package, a.target)
                                if crates[k]["source"] is not None]
    Path(a.notices).write_text(document(per_program, crates, licenses_dir, a.target))
    bom = sbom(per_program, crates, a.version, a.commit, a.target)
    Path(a.sbom).write_text(json.dumps(bom, indent=1, sort_keys=True) + "\n")
    count = len({k for names in per_program.values() for k in names})
    digest = hashlib.sha256(Path(a.notices).read_bytes()).hexdigest()[:12]
    print(f"licence list: {count} third-party crates, {digest}")


main()
