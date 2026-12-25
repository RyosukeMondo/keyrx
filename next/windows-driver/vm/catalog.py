#!/usr/bin/env python3
# SPDX-License-Identifier: MIT OR AGPL-3.0-or-later
"""Makes the catalog of a driver package, not yet signed: the list of its files
and their hashes, in the form Windows 10 and later expects.

    catalog.py OUT.cat FILE...

Microsoft's own tools for this run only on Windows (makecat.exe needs functions
that Wine does not have). A program file is hashed as its signature does it,
without checksum and signature, so it may be signed before or after.
"""
import hashlib
import struct
import sys
import time
import uuid
from pathlib import Path

LIST, LIST_USE, MEMBER = "1.3.6.1.4.1.311.10.1", "1.3.6.1.4.1.311.12.1.1", "1.3.6.1.4.1.311.12.1.3"
NAME_VALUE, MEMBER_INFO = "1.3.6.1.4.1.311.12.2.1", "1.3.6.1.4.1.311.12.2.3"
CONTENT, PROGRAM, PLAIN = "1.3.6.1.4.1.311.2.1.4", "1.3.6.1.4.1.311.2.1.15", "1.3.6.1.4.1.311.2.1.25"
SIGNED_DATA, SHA256 = "1.2.840.113549.1.7.2", "2.16.840.1.101.3.4.2.1"
SYSTEMS = "2:10.0"  # Windows 10 and later
PLAIN_TEXT = 0x10010001  # the kind of every note: its name and value as they are


# --- DER: a tag, a length, the content ---

def der(tag, *parts):
    body = b"".join(parts)
    size = len(body)
    if size < 128:
        return bytes([tag, size]) + body
    length = size.to_bytes((size.bit_length() + 7) // 8, "big")
    return bytes([tag, 0x80 | len(length)]) + length + body


def seq(*parts):
    return der(0x30, *parts)


def set_of(*parts):
    return der(0x31, *sorted(parts))


def octets(data):
    return der(0x04, data)


def integer(value):
    return der(0x02, value.to_bytes(value.bit_length() // 8 + 1, "big"))


def oid(text):
    first, second, *rest = map(int, text.split("."))
    out = bytearray([first * 40 + second])
    for number in rest:
        chunk = [number & 0x7F]
        while number := number >> 7:
            chunk.append(0x80 | number & 0x7F)
        out += bytes(reversed(chunk))
    return der(0x06, bytes(out))


NULL = der(0x05)
NO_NAME = der(0xA2, der(0x80))  # a link to nothing


# --- The catalog ---

def program_hash(data, algorithm):
    """The hash of a PE file without its checksum, its signature and the entry that points to it."""
    header = struct.unpack_from("<I", data, 0x3C)[0]
    optional = header + 24
    wide = struct.unpack_from("<H", data, optional)[0] == 0x20B
    checksum, entry = optional + 64, optional + (144 if wide else 128)
    start, size = struct.unpack_from("<II", data, entry)
    end = start if size else len(data)
    if size and start + size != len(data):
        sys.exit("catalog.py: something follows the signature of the program")
    body = data[:checksum] + data[checksum + 4:entry] + data[entry + 8:end]
    return hashlib.new(algorithm, body + bytes(-end % 8)).digest()


def name_value(name, value):
    return seq(der(0x1E, name.encode("utf-16-be")), integer(PLAIN_TEXT), octets((value + "\0").encode("utf-16-le")))


def attribute(kind, value):
    return seq(oid(kind), set_of(value))


def members(name, data):
    """Two entries for each file: SHA-1, the old short form, and SHA-256 with its kind."""
    program = data[:2] == b"MZ"
    digest = {a: program_hash(data, a) if program else hashlib.new(a, data).digest() for a in ("sha1", "sha256")}
    about = [attribute(MEMBER_INFO, der(0x80 if program else 0x82)),
             attribute(NAME_VALUE, name_value("OSAttr", SYSTEMS)),
             attribute(NAME_VALUE, name_value("File", name.lower()))]
    if program:
        kind = seq(oid(PROGRAM), seq(der(0x03, b"\x05\xa0"), der(0xA0, NO_NAME)))
    else:
        kind = seq(oid(PLAIN), NO_NAME)
    content = attribute(CONTENT, seq(kind, seq(seq(oid(SHA256), NULL), octets(digest["sha256"]))))
    yield digest["sha1"], seq(octets(digest["sha1"]), set_of(*about))
    yield digest["sha256"], seq(octets(digest["sha256"]), set_of(*about, content))


def trust_list(files, identifier, utc, extra):
    entries = sorted(entry for name, data in files for entry in members(name, data))
    extensions = [seq(oid(NAME_VALUE), octets(name_value(name, value))) for name, value in extra]
    return seq(seq(oid(LIST_USE)), octets(identifier), der(0x17, utc.encode()), seq(oid(MEMBER), NULL),
               seq(*(encoded for _, encoded in entries)), *([der(0xA0, seq(*extensions))] if extensions else []))


def unsigned(content):
    """The envelope a signature goes into, still without one."""
    return seq(oid(SIGNED_DATA), der(0xA0, seq(integer(1), der(0x31, seq(oid(SHA256), NULL)),
                                               seq(oid(LIST), der(0xA0, content)), der(0x31))))


def main():
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    out, *paths = map(Path, sys.argv[1:])
    files = [(p.name, p.read_bytes()) for p in paths]
    now = time.strftime("%y%m%d%H%M%SZ", time.gmtime())
    out.write_bytes(unsigned(trust_list(files, uuid.uuid4().bytes, now, [("OS", "_v100_X64")])))


if __name__ == "__main__":
    main()
