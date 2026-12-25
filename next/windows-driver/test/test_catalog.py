# SPDX-License-Identifier: MIT OR AGPL-3.0-or-later
"""Holds vm/catalog.py to what it made when its list was byte for byte the list
of a real driver package signed through Microsoft's tools (document 27)."""
import hashlib
import importlib.util
import struct
from pathlib import Path

path = Path(__file__).parent.parent / "vm/catalog.py"
spec = importlib.util.spec_from_file_location("catalog", path)
catalog = importlib.util.module_from_spec(spec)
spec.loader.exec_module(catalog)


def program(checksum=0, signature=b""):
    data = bytearray(0x400)
    data[:2] = b"MZ"
    struct.pack_into("<I", data, 0x3C, 0x80)
    data[0x80:0x84] = b"PE\0\0"
    struct.pack_into("<H", data, 0x98, 0x20B)
    struct.pack_into("<I", data, 0x98 + 64, checksum)
    if signature:
        struct.pack_into("<II", data, 0x98 + 144, len(data), len(signature))
    return bytes(data) + signature


plain, signed = program(), program(checksum=7, signature=b"s" * 16)
assert catalog.program_hash(plain, "sha256") == catalog.program_hash(signed, "sha256"), "signing changes the hash"
changed = bytearray(plain)
changed[0x300] ^= 1
assert catalog.program_hash(bytes(changed), "sha256") != catalog.program_hash(plain, "sha256")

made = catalog.trust_list([("A.inf", b"[Version]\r\n"), ("A.sys", plain)], bytes(16), "260101000000Z", [("OS", "_v100_X64")])
digest = hashlib.sha256(made).hexdigest()
assert digest == "39e89cc26d3dfea7a50e7dbbecfbe54bf068d73bc1b8593d9a451e728382158d", digest
print("catalog: ok,", len(made), "bytes as before")
