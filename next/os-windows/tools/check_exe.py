#!/usr/bin/env python3
"""Checks finished programs of keyrx for Windows: which functions they can call.
Fails on a function that is not in the list of the program, on a network library outside the viewer,
on the version for trials, on a missing manifest and on paths of the PC that built it.

    check_exe.py PROGRAM.exe... [--write]     --write makes the lists anew

imports.txt is the list of the programs that see keys, imports-tray.txt that of
the sign in the tray, including foreground-only layout registration.
"""
import sys
from pathlib import Path

here = Path(__file__).resolve().parent
sys.path.insert(0, str(here.parents[1] / "os-windows-probe/tools"))
from check_exe import NETWORK, Exe  # noqa: E402

# Would reach into other programs, install something or read what is typed in
# another way than by the hook. Raw Input is allowed since 2026-12-27 by the owner
# (docs/rebuild/17-decisions.md), for src/windows/past.rs. The tray has a separate foreground-only registration window.
NEVER = ("WriteProcessMemory", "ReadProcessMemory", "CreateRemoteThread", "CreateService",
         "OpenSCManager", "ShellExecute", "WinExec", "OpenClipboard", "ToUnicode", "SetWindowsHookExA", "AttachThreadInput")
# The sign starts itself with more rights (Windows asks the user) and opens the
# settings file: that is what this call is for.
TRAY, TRAY_MAY = "keyrx-tray.exe", ("ShellExecuteExW",)
WINDOW, TERMINAL = 2, 3


def list_of(path):
    return here / ("imports-tray.txt" if Path(path).name == TRAY else "imports.txt")


def wrong_with(path):
    allowed = set(list_of(path).read_text().split("\n")) - {""}
    may = TRAY_MAY if Path(path).name == TRAY else ()
    exe = Exe(path, (WINDOW, TERMINAL))
    imports = exe.imports()
    for name in sorted(imports - allowed):
        yield f"not in {list_of(path).name}: {name}"
    for name in sorted(imports):
        if name.split()[1].startswith(NEVER) and name.split()[1] not in may:
            yield f"must never be used: {name}"
    libraries = {name.split()[0] for name in imports}
    for library in sorted(libraries):
        # Only the tray may listen on loopback. The import list allows no
        # address lookup or outgoing connect. The two key handlers have none.
        if Path(path).name == TRAY and library == "ws2_32.dll":
            continue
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
        for one in {list_of(path) for path in paths}:
            ours = [p for p in paths if list_of(p) == one]
            every = set().union(*(Exe(p, (WINDOW, TERMINAL)).imports() for p in ours))
            one.write_text("\n".join(sorted(every)) + "\n")
    wrong = [w for path in paths for w in wrong_with(path)]
    print("\n".join(wrong) or "ok")
    sys.exit(bool(wrong))


main()
