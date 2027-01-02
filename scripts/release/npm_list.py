"""npm_list.py PAGES OUT.json: the npm packages whose code is in the built pages.

Read from the source maps of the build, so it is what was bundled and not what
package.json names. Every package needs a licence text; without one this fails.
"""
import json
import sys
from pathlib import Path

TEXT_NAMES = ("LICEN", "COPYING", "NOTICE", "COPYRIGHT")


def package_folder(source):
    """The folder of the npm package a source file belongs to, or None."""
    parts = source.parts
    if "node_modules" not in parts:
        return None
    at = len(parts) - 1 - parts[::-1].index("node_modules")
    length = 2 if parts[at + 1].startswith("@") else 1
    return Path(*parts[:at + 1 + length])


def describe(folder):
    meta = json.loads((folder / "package.json").read_text())
    texts = [[p.name, p.read_text(errors="replace")] for p in sorted(folder.iterdir())
             if p.is_file() and p.name.upper().startswith(TEXT_NAMES)]
    if not texts:
        sys.exit(f"error: the npm package {meta['name']} ships no licence text")
    return {"name": meta["name"], "version": meta["version"],
            "license": meta.get("license", ""), "texts": texts}


def main():
    pages, out = Path(sys.argv[1]), Path(sys.argv[2])
    maps = sorted(pages.rglob("*.map"))
    if not maps:
        sys.exit("error: the build wrote no source maps")
    folders = set()
    for path in maps:
        for source in json.loads(path.read_text()).get("sources", []):
            folder = package_folder((path.parent / source).resolve())
            if folder:
                folders.add(folder)
    packages = sorted((describe(f) for f in folders), key=lambda p: (p["name"], p["version"]))
    if not packages:
        sys.exit("error: no npm package found in the maps")
    out.write_text(json.dumps(packages, indent=1) + "\n")
    print("npm packages in the pages: " + ", ".join(f"{p['name']} {p['version']}" for p in packages))


main()
