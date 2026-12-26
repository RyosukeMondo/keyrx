# SPDX-License-Identifier: MIT OR AGPL-3.0-or-later
"""plugs.py ROUNDS SEED: kbd1 goes out and in while its own key is held and two others type.

In the container of the VM, over one connection (QEMU takes no second one):
  docker exec -i -e PYTHONPATH=/vm keyrx-winvm python3 - ROUNDS SEED < plugs.py
Prints how often the others pressed B and let it go.
"""
import random
import sys
import time

import keyboards as board  # vagrant/windows/keyboards.py

rounds, chance, typed = int(sys.argv[1]), random.Random(int(sys.argv[2])), 0
qemu = board.Qemu()


def key(name, code, down):
    qemu.call("input-send-event", **board.key_message(name, code, down))


def others_type(seconds):
    global typed
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        for down in (True, False):
            key("kbd2" if typed % 2 else "ps2", "b", down)
            time.sleep(0.024)
        typed += 1


def until(there):
    for _ in range(100):
        if board.is_plugged(qemu, "kbd1") == there:
            return
        others_type(0.05)
    sys.exit(f"kbd1 is still {'out' if there else 'in'}")


for _ in range(rounds):
    key("kbd1", "a", True)
    others_type(chance.uniform(0.02, 0.6))
    qemu.call("device_del", id="kbd1")
    until(False)
    others_type(chance.uniform(0, 1))
    qemu.call("device_add", **board.usb_device("kbd1"))
    until(True)
    # Now and then too short for Windows to have made it ready.
    others_type(chance.uniform(0.1, 2.5))
print(typed)
