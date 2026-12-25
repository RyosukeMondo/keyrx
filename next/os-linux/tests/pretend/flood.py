"""Another program on the bus given as argument: it sends signals to everybody
as fast as it can, in the name of logind, small ones and too long ones. Prints
how many bytes it sent when standard input ends."""

import sys
import threading

import dbus
import dbus.lowlevel

bus = dbus.bus.BusConnection(sys.argv[1])
names = [n for n in bus.list_names() if n.startswith(":")]
others = [n for n in names if n != bus.get_unique_name()]
ended = threading.Event()
threading.Thread(target=lambda: (sys.stdin.read(), ended.set())).start()


def signal(to, member, text):
    message = dbus.lowlevel.SignalMessage(
        "/org/freedesktop/login1/session/mine", "org.freedesktop.login1.Session", member
    )
    message.append(text, signature="s")
    message.set_destination(to)
    bus.send_message(message)
    return len(text)


sent = 0
while not ended.is_set():
    for to in others:
        sent += signal(to, "Lock", "x" * 60_000)
        sent += signal(to, "Lock", "x" * 200_000)
        sent += signal(to, "Lock", "")
    bus.flush()
print(sent, flush=True)
