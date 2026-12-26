#!/usr/bin/env python3
"""keyboards.py: the emulated keyboards of the test VM, worked from outside Windows. Runs in the container.

  keyboards.py list                        the keyboards
  keyboards.py press KBD CHORD...          press and release, one chord after the other: a  shift+a  ctrl+alt+delete
  keyboards.py down KBD KEY... | up KBD KEY...
  keyboards.py type KBD TEXT               letters, digits, space and newline only (the rest depends on the layout)
  keyboards.py type KBD -                  the same, TEXT from standard input: a password is then in no list of processes
  keyboards.py unplug KBD | plug KBD [PORT]
  keyboards.py click X Y                   the mouse, in pixels of the screen: only that brings a window to the front surely
  keyboards.py shot FILE.png               the screen
  keyboards.py boot-cd                     answer "Press any key to boot from CD"
  keyboards.py qemu-args                   for the Vagrantfile

KEY is a QKeyCode of QEMU (henkan, muhenkan, yen, ro, grave_accent for the key left of 1, ...). The kana key is
katakanahiragana; QEMU drops hiragana on USB. KEYRX_KEY_MS is the pause after each event, 20 by default.

How an event finds one keyboard: QEMU sends an event that names a display to the keyboard bound to that display
(`-device usb-kbd,display=ID`, docs/multiseat.txt, ui/input.c). So each USB keyboard gets a display of its own, which
nobody looks at. An event without a display goes to the PS/2 keyboard, the only one that is not bound.
"""
import json
import os
import socket
import sys
import time

QMP_SOCKET = "/state/run/qmp.sock"
# Two with fixed serial numbers. kbd3 has none of its own: QEMU makes one from the port, so in another port it is
# another keyboard to Windows. All are the same model.
USB = {
    "kbd1": {"port": 1, "serial": "KEYRX-1"},
    "kbd2": {"port": 2, "serial": "KEYRX-2"},
    "kbd3": {"port": 3},
}
KEYBOARDS = ["ps2", *USB]


def route(name):
    return f"route-{name}"


def usb_device(name, port=None):
    device = {"driver": "usb-kbd", "id": name, "bus": "xhci.0", "display": route(name), **USB[name]}
    return {**device, "port": str(port or device["port"])}


def as_option(device):
    rest = [f"{key}={value}" for key, value in device.items() if key != "driver"]
    return ",".join([device["driver"], *rest])


def qemu_args():
    """The routing displays sit in function 1 of a slot without function 0: a guest does not look there."""
    devices = ["qemu-xhci,id=xhci,p2=8,p3=8"]
    for number, name in enumerate(USB):
        devices.append(f"bochs-display,id={route(name)},addr={0x10 + number:x}.1")
        devices.append(as_option(usb_device(name)))
    devices.append("usb-tablet,bus=xhci.0,port=4")
    return [word for device in devices for word in ("-device", device)]


class Qemu:
    def __init__(self, path=QMP_SOCKET):
        self.socket = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.socket.settimeout(30)
        self.socket.connect(path)
        self.lines = self.socket.makefile("r", encoding="utf-8")
        self.lines.readline()
        self.call("qmp_capabilities")

    def call(self, command, **arguments):
        message = {"execute": command, "arguments": arguments}
        self.socket.sendall(json.dumps(message).encode() + b"\n")
        for line in self.lines:
            answer = json.loads(line)
            if "error" in answer:
                raise RuntimeError(f"{command}: {answer['error']['desc']}")
            if "return" in answer:
                return answer["return"]
        raise RuntimeError(f"{command}: QEMU closed the connection")


def key_message(keyboard, key, down):
    event = {"type": "key", "data": {"down": down, "key": {"type": "qcode", "data": key}}}
    message = {"events": [event]}
    if keyboard != "ps2":
        message["device"] = route(keyboard)
    return message


def chord_steps(chord):
    keys = chord.split("+")
    return [(key, True) for key in keys] + [(key, False) for key in reversed(keys)]


def text_chords(text):
    names = {" ": "spc", "\n": "ret"}
    chords = []
    for letter in text:
        if letter not in names and not (letter.isascii() and letter.isalnum()):
            # Not which one: the text can be a password.
            raise ValueError("can type only letters, digits, space and newline: use press")
        chords.append(names.get(letter) or (f"shift+{letter.lower()}" if letter.isupper() else letter))
    return chords


def is_plugged(qemu, keyboard):
    return any(item["name"] == keyboard for item in qemu.call("qom-list", path="/machine/peripheral"))


def played(word):
    """`+a` goes down, `-a` up, `150` waits so many milliseconds."""
    if word.isdigit():
        return int(word) / 1000
    if len(word) < 2 or word[0] not in "+-":
        raise ValueError(f"play knows +KEY, -KEY and milliseconds, not {word!r}")
    return word[1:], word[0] == "+"


def play(qemu, keyboard, words, pause):
    """A whole round in one call, so that the times between its keys are those that were asked for."""
    for step in [played(word) for word in words]:
        if isinstance(step, float):
            time.sleep(step)
        else:
            send(qemu, keyboard, [step], pause)


def send(qemu, keyboard, steps, pause):
    """One event at a time: a USB keyboard of QEMU holds 16 events, is read every 8 ms, and drops what is too many."""
    if keyboard != "ps2" and not is_plugged(qemu, keyboard):
        # QEMU would give the key to the PS/2 keyboard: a false result in every test that tells keyboards apart.
        raise ValueError(f"{keyboard} is unplugged")
    for key, down in steps:
        qemu.call("input-send-event", **key_message(keyboard, key, down))
        time.sleep(pause)


def click(qemu, x, y, size=(1280, 800)):
    """The tablet counts 0 to 32767 over the whole screen, whose size Windows keeps at 1280 x 800."""
    places = [{"type": "abs", "data": {"axis": axis, "value": at * 32767 // whole}}
              for axis, at, whole in zip("xy", (x, y), size)]
    qemu.call("input-send-event", events=places)
    for down in (True, False):
        time.sleep(0.05)
        qemu.call("input-send-event", events=[{"type": "btn", "data": {"button": "left", "down": down}}])


def boot_cd(seconds=60):
    """The disk is empty, so the firmware tries the CD, whose loader waits a few seconds for any key."""
    end = time.monotonic() + seconds
    qemu = None
    while time.monotonic() < end:
        try:
            qemu = qemu or Qemu()
            send(qemu, "ps2", chord_steps("spc"), 0.1)
        except (OSError, RuntimeError):
            qemu = None
        time.sleep(1)


def work_keyboard(command, keyboard, rest):
    if keyboard not in KEYBOARDS:
        raise ValueError(f"no keyboard {keyboard!r}; there are: {' '.join(KEYBOARDS)}")
    pause = int(os.environ.get("KEYRX_KEY_MS", "20")) / 1000
    if command in ("plug", "unplug"):
        if keyboard == "ps2":
            raise ValueError("a PS/2 keyboard cannot be unplugged")
        if command == "unplug":
            Qemu().call("device_del", id=keyboard)
        else:
            Qemu().call("device_add", **usb_device(keyboard, rest[0] if rest else None))
        return
    if command == "play":
        play(Qemu(), keyboard, rest, pause)
        return
    if command == "type":
        text = sys.stdin.read().removesuffix("\n") if rest == ["-"] else " ".join(rest)
        steps = [step for chord in text_chords(text) for step in chord_steps(chord)]
    elif command == "press":
        steps = [step for chord in rest for step in chord_steps(chord)]
    else:
        steps = [(key, command == "down") for key in rest]
    send(Qemu(), keyboard, steps, pause)


def main(arguments):
    command, rest = (arguments[0], arguments[1:]) if arguments else ("", [])
    if command == "qemu-args":
        print(json.dumps(qemu_args()))
    elif command == "list":
        print("ps2   PS/2 keyboard")
        for name, device in USB.items():
            print(f"{name}  USB port {device['port']}, serial {device.get('serial', 'made by QEMU from the port')}")
    elif command == "boot-cd":
        boot_cd()
    elif command == "click" and len(rest) == 2:
        click(Qemu(), int(rest[0]), int(rest[1]))
    elif command == "shot" and len(rest) == 1:
        Qemu().call("screendump", filename=rest[0], device="screen", format="png")
    elif command in ("press", "down", "up", "type", "play", "plug", "unplug") and rest:
        work_keyboard(command, rest[0], rest[1:])
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    try:
        main(sys.argv[1:])
    except (OSError, RuntimeError, ValueError) as problem:
        sys.exit(f"keyboards.py: {problem}")
