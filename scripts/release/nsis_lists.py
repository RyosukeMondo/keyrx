"""nsis_lists.py WORK: turn files.txt and dirs.txt into the NSIS include files."""
import sys
from pathlib import Path

work = Path(sys.argv[1])
files = (work / "files.txt").read_text().splitlines()
dirs = (work / "dirs.txt").read_text().splitlines()
if not files or any('"' in name or "$" in name for name in files + dirs):
    sys.exit("error: no files, or a name the installer cannot quote")


def folder_of(name):
    return "\\" + name.rsplit("\\", 1)[0] if "\\" in name else ""


install = [f'SetOutPath "$INSTDIR{folder_of(f)}"\nFile "payload\\{f}"' for f in files]
remove = [f'Delete "$INSTDIR\\{f}"' for f in files]
remove += [f'RMDir "$INSTDIR\\{d}"' for d in dirs]
(work / "install-files.nsh").write_text("\n".join(install) + "\n")
(work / "remove-files.nsh").write_text("\n".join(remove) + "\n")
