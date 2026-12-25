#!/usr/bin/env python3
"""Checks the finished probe: what it can ask of Windows, and that it is the
version for the PC. Fails on every imported function that is not listed in
imports.txt, on every name of a network library, and on a wrong manifest.

    check_exe.py PROGRAM.exe [--write]     --write makes a new imports.txt
"""
import struct
import sys
from pathlib import Path

LIST = Path(__file__).with_name("imports.txt")
NETWORK = "ws2_32 wsock32 wininet winhttp urlmon mswsock dnsapi iphlpapi netapi32 websocket webio rpcrt4 wship6 httpapi ncrypt schannel secur32".split()
# Only the version for the tests has this.
FAULTS = "KEYRX_PROBE_FAULT"
# Would write to the registry, start programs, send keys or install something.
NEVER = ("RegOpen", "RegCreate", "RegSet", "RegDelete", "RegQuery", "CreateProcessA", "CreateProcessInternal", "CreateProcessAsUser", "CreateProcessWith", "ShellExecute", "WinExec", "SendInput", "keybd_event",
         "CreateService", "OpenSCManager", "OpenProcess", "WriteProcessMemory",
         "CreateRemoteThread", "SystemParametersInfo", "OpenClipboard", "GetKeyState",
         "GetAsyncKeyState", "GetKeyboardState", "ToUnicode", "MapVirtualKey",
         "GetKeyNameText")


class Exe:
    def __init__(self, path, kinds=(2,)):
        self.data = Path(path).read_bytes()
        pe = self.u32(0x3C)
        assert self.data[pe:pe + 4] == b"PE\0\0", "no Windows program"
        sections, optional = self.u16(pe + 6), pe + 24
        assert self.u16(optional) == 0x20B, "not 64 bit"
        assert self.u16(optional + 68) in kinds, "window or terminal: not as expected"
        self.folders = optional + 112
        table = optional + self.u16(pe + 20)
        self.sections = [struct.unpack_from("<8x4I", self.data, table + 40 * n)
                         for n in range(sections)]

    def u16(self, at):
        return struct.unpack_from("<H", self.data, at)[0]

    def u32(self, at):
        return struct.unpack_from("<I", self.data, at)[0]

    def place(self, address):
        for size, start, raw_size, raw in self.sections:
            if start <= address < start + max(size, raw_size):
                return address - start + raw
        raise ValueError(f"address {address:#x} is in no section")

    def text(self, address):
        at = self.place(address)
        return self.data[at:self.data.index(b"\0", at)].decode("ascii")

    def folder(self, number):
        return self.u32(self.folders + 8 * number)

    def functions(self, address):
        at = self.place(address)
        while entry := struct.unpack_from("<Q", self.data, at)[0]:
            yield f"#{entry & 0xffff}" if entry >> 63 else self.text(entry + 2)
            at += 8

    def imports(self):
        found = set()
        # The normal table, and the one for libraries loaded at first use.
        for number, size, name_at, names_at in ((1, 20, 12, 0), (13, 32, 4, 16)):
            if not self.folder(number):
                continue
            at = self.place(self.folder(number))
            while name := self.u32(at + name_at):
                library = self.text(name).lower()
                names = self.u32(at + names_at) or self.u32(at + 16)
                found |= {f"{library} {f}" for f in self.functions(names)}
                at += size
        return found

    def mentions(self, word):
        low = self.data.lower()
        return word.lower().encode() in low or word.lower().encode("utf-16-le") in low


def main():
    exe = Exe(sys.argv[1])
    imports = exe.imports()
    if "--write" in sys.argv:
        LIST.write_text("\n".join(sorted(imports)) + "\n")
    allowed = set(LIST.read_text().split("\n")) - {""}
    wrong = [f"not in imports.txt: {name}" for name in sorted(imports - allowed)]
    wrong += [f"must never be used: {n}" for n in sorted(imports) if n.split()[1].startswith(NEVER)]
    wrong += [f"names a network library: {word}" for word in NETWORK if exe.mentions(word)]
    if exe.mentions(FAULTS):
        wrong.append("this is the version that breaks on purpose")
    if b'level="asInvoker" uiAccess="false"' not in exe.data:
        wrong.append("the manifest is missing")
    if b"/home/" in exe.data:
        wrong.append("holds a path of the PC it was built on")
    libraries = sorted({name.split()[0] for name in imports})
    print(f"{len(imports)} functions of {len(libraries)} libraries: {', '.join(libraries)}")
    print("\n".join(wrong) or "ok")
    sys.exit(bool(wrong))


if __name__ == "__main__":
    main()
