"""Reads NUL-separated paths; prints those that are Windows drivers.

A driver is a PE file with the subsystem "native" (1), whatever its name.
"""
import struct
import sys


def is_driver(path):
    with open(path, "rb") as file:
        head = file.read(4096)
    if head[:2] != b"MZ" or len(head) < 64:
        return False
    pe = struct.unpack_from("<I", head, 0x3C)[0]
    subsystem = pe + 24 + 68
    if len(head) < subsystem + 2 or head[pe:pe + 4] != b"PE\0\0":
        return False
    return struct.unpack_from("<H", head, subsystem)[0] == 1


for name in sys.stdin.buffer.read().split(b"\0"):
    if name and is_driver(name):
        print(name.decode(errors="replace"))
