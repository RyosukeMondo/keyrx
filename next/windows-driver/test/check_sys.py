#!/usr/bin/env python3
# SPDX-License-Identifier: MIT OR AGPL-3.0-or-later
"""check_sys.py FILE.sys: what lld lets through and the kernel of Windows does not. Called by build.sh.

Both were seen in Windows 11 26300.9457 on 2026-12-26: with the flag for terminal servers the load fails with error 487; with a section that
nobody may read, Windows stops with bug check 0x1A while it loads the file.
"""
import struct
import sys

TERMINAL_SERVER, READ, WRITE, EXECUTE = 0x8000, 0x40000000, 0x80000000, 0x20000000


def faults(data):
    pe = struct.unpack_from("<I", data, 60)[0]
    count, optional = struct.unpack_from("<H", data, pe + 6)[0], struct.unpack_from("<H", data, pe + 20)[0]
    if struct.unpack_from("<H", data, pe + 24 + 70)[0] & TERMINAL_SERVER:
        yield "marked for terminal servers: /tsaware:no"
    for at in range(pe + 24 + optional, pe + 24 + optional + 40 * count, 40):
        name, rights = data[at:at + 8].rstrip(b"\0").decode(), struct.unpack_from("<I", data, at + 36)[0]
        if not rights & READ:
            yield f"section {name} cannot be read: /merge it"
        if rights & WRITE and rights & EXECUTE:
            yield f"section {name} can be written and executed: memory integrity refuses that"


if __name__ == "__main__":
    with open(sys.argv[1], "rb") as file:
        found = list(faults(file.read()))
    sys.exit("\n".join(f"{sys.argv[1]}: {fault}" for fault in found) if found else 0)
