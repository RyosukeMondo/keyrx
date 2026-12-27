#!/usr/bin/env python3
"""Checks finished programs of keyrx for Windows: which functions they can call.
Fails on a function that is not in imports.txt, on a network library, on the
version for trials, on a missing manifest and on paths of the PC that built it.

    check_exe.py PROGRAM.exe... [--write]     --write makes a new imports.txt
"""
import sys
from pathlib import Path

here = Path(__file__).resolve().parent
sys.path.insert(0, str(here.parents[1] / "os-windows-probe/tools"))
from check_exe import NETWORK, Exe  # noqa: E402

LIST = here / "imports.txt"
# Would reach into other programs, install something or read what is typed in
# another way than by the hook. Raw Input is allowed since 2026-12-27 by the owner
# (docs/rebuild/17-decisions.md), only for src/windows/past.rs.
NEVER = ("WriteProcessMemory", "ReadProcessMemory", "CreateRemoteThread", "CreateService",
         "OpenSCManager", "ShellExecute", "WinExec", "OpenClipboard", "ToUnicode", "SetWindowsHookExA", "AttachThreadInput")
WINDOW, TERMINAL = 2, 3


def wrong_with(path, allowed):
    exe = Exe(path, (WINDOW, TERMINAL))
    imports = exe.imports()
    for name in sorted(imports - allowed):
        yield f"not in imports.txt: {name}"
    for name in sorted(imports):
        if name.split()[1].startswith(NEVER):
            yield f"must never be used: {name}"
    libraries = {name.split()[0] for name in imports}
    for library in sorted(libraries):
        if library.removesuffix(".dll") in NETWORK:
            yield f"a network library: {library}"
    if exe.mentions("KEYRX_FAULT"):
        yield "this is the version that breaks on purpose"
    if b'level="asInvoker" uiAccess="false"' not in exe.data:
        yield "the manifest is missing"
    # Libraries only from the folder of Windows (LOAD_LIBRARY_SEARCH_SYSTEM32).
    if not exe.folder(10) or exe.u16(exe.place(exe.folder(10)) + 0x4E) != 0x800:
        yield "it would load libraries from its own folder"
    if any(home in exe.data for home in (b"/home/", b"/Users/", b"/Volumes/")):
        yield "holds a path of the PC it was built on"
    print(f"{Path(path).name}: {len(imports)} functions of {', '.join(sorted(libraries))}")


def main():
    paths = [a for a in sys.argv[1:] if a != "--write"]
    if "--write" in sys.argv:
        every = set().union(*(Exe(p, (WINDOW, TERMINAL)).imports() for p in paths))
        LIST.write_text("\n".join(sorted(every)) + "\n")
    allowed = set(LIST.read_text().split("\n")) - {""}
    wrong = [w for path in paths for w in wrong_with(path, allowed)]
    print("\n".join(wrong) or "ok")
    sys.exit(bool(wrong))


main()
