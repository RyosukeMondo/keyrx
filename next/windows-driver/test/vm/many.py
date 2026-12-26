#!/usr/bin/env python3
# SPDX-License-Identifier: MIT OR AGPL-3.0-or-later
"""many.py: thousands of keys on several pretend keyboards at once, and whether each came with the number of its keyboard.

  many.py send SEED PRESSES KBD...        in the container of the VM: docker exec -i -e PYTHONPATH=/vm keyrx-winvm python3 - send ...
  many.py check FILE SEED PRESSES KBD...  FILE from watch.exe; prints one line for each keyboard; exit 1 when a key is lost, moved or strange

The keys are random but the same for the same SEED, so a key that arrives with the number of another keyboard is seen.
"""
import collections
import random
import sys
import time

CODES = dict(zip("abcdefghijklmnopqrstuvwxyz1234567890", [
    0x1E, 0x30, 0x2E, 0x20, 0x12, 0x21, 0x22, 0x23, 0x17, 0x24, 0x25, 0x26, 0x32, 0x31, 0x18, 0x19, 0x10, 0x13, 0x1F, 0x14, 0x16,
    0x2F, 0x11, 0x2D, 0x15, 0x2C, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B]))
MARK, ROUND = 0x4B580000, 0.024  # a pretend USB keyboard is read every 8 ms


def plan(seed, presses, keyboards):
    """For each keyboard its presses, in order. Now and then two keys overlap, as when somebody types fast."""
    chance = random.Random(int(seed))
    return {name: [chance.choice(list(CODES)) for _ in range(int(presses) // len(keyboards))] for name in keyboards}


def steps(keys):
    for first, second in zip(keys[::2], keys[1::2]):
        yield from ([(first, 1), (second, 1), (first, 0), (second, 0)] if first < second else
                    [(first, 1), (first, 0), (second, 1), (second, 0)])


def send(seed, presses, *keyboards):
    import keyboards as board  # vagrant/windows/keyboards.py
    qemu = board.Qemu()
    began = time.monotonic()
    for number, together in enumerate(zip(*(steps(keys) for keys in plan(seed, presses, keyboards).values()))):
        for name, (key, down) in zip(keyboards, together):
            qemu.call("input-send-event", **board.key_message(name, key, bool(down)))
        time.sleep(max(0, began + (number + 1) * ROUND - time.monotonic()))
    print(f"sent in {time.monotonic() - began:.0f} s")


def check(file, seed, presses, *keyboards):
    came = collections.defaultdict(list)
    with open(file, encoding="utf-8-sig") as lines:
        for line in lines:
            words = line.split()
            if words[0] == "hook":
                came[int(words[4], 16)].append((int(words[2], 16), int(not int(words[3], 16) & 0x80)))
    wanted = {name: [(CODES[key], down) for key, down in steps(keys)] for name, keys in plan(seed, presses, keyboards).items()}
    good = True
    for mark, events in sorted(came.items()):
        owner = [name for name, keys in wanted.items() if keys == events]
        good &= len(owner) == 1 and mark >> 16 == MARK >> 16
        print(f"mark {mark:#x}: {len(events)} events: {owner[0] if owner else 'NOT the keys of one keyboard'}")
        for name in owner:
            del wanted[name]
    print("complete, in order, each with the number of its keyboard" if good and not wanted else f"WRONG; not found: {list(wanted)}")
    return 0 if good and not wanted else 1


if __name__ == "__main__":
    sys.exit(globals()[sys.argv[1]](*sys.argv[2:]) if sys.argv[1:2] in (["send"], ["check"]) else __doc__)
