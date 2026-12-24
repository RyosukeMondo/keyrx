"""Print the one version of the packages named in argv[1]; stdin is `cargo metadata`."""
import json
import sys

wanted = sys.argv[1].split()
found = {p["name"]: p["version"] for p in json.load(sys.stdin)["packages"]}
missing = [name for name in wanted if name not in found]
if missing or not wanted:
    sys.exit(f"error: no such package in the workspace: {missing or '(empty list)'}")
versions = sorted({found[name] for name in wanted})
if len(versions) != 1:
    sys.exit(f"error: released packages have different versions: {versions}")
print(versions[0])
