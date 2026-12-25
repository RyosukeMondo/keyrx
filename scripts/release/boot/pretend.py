"""A pretend keyboard: `pretend.py NAME`. Prints its event node and keeps it
until the process ends. No key is ever pressed on it."""

import fcntl
import os
import struct
import sys
import time

UI_SET_EVBIT = 0x40045564
UI_SET_KEYBIT = 0x40045565
UI_DEV_CREATE = 0x5501
UI_DEV_SETUP = 0x405C5503
UI_GET_SYSNAME = 0x8040552C  # 64 bytes
EV_KEY = 1


def main(name: str) -> None:
    device = os.open("/dev/uinput", os.O_WRONLY)
    fcntl.ioctl(device, UI_SET_EVBIT, EV_KEY)
    for key in range(1, 120):  # Escape to Pause: an ordinary keyboard
        fcntl.ioctl(device, UI_SET_KEYBIT, key)
    # struct uinput_setup: bus, vendor, product, version, name, ff_effects_max
    setup = struct.pack("<HHHH80sI", 6, 0, 0, 1, name.encode(), 0)
    fcntl.ioctl(device, UI_DEV_SETUP, setup)
    fcntl.ioctl(device, UI_DEV_CREATE)
    answer = fcntl.ioctl(device, UI_GET_SYSNAME, bytes(64))
    folder = "/sys/devices/virtual/input/" + answer.split(b"\0")[0].decode()
    time.sleep(0.5)
    (event,) = [entry for entry in os.listdir(folder) if entry.startswith("event")]
    print("/dev/input/" + event, flush=True)
    time.sleep(600)


main(sys.argv[1])
