"""As much of logind as keyrx asks for, on the bus given as argument.

One order per line on standard input, answered by "done".
"""

import sys

import dbus
import dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib

NAME = "org.freedesktop.login1"
ROOT = "/org/freedesktop/login1"
SESSION = NAME + ".Session"
PROPERTIES = "org.freedesktop.DBus.Properties"

DBusGMainLoop(set_as_default=True)
bus = dbus.bus.BusConnection(sys.argv[1])
name = dbus.service.BusName(NAME, bus)
sessions = {}


def seat(name):
    return dbus.Struct((name, dbus.ObjectPath(ROOT + "/seat/x")))


class Session(dbus.service.Object):
    def __init__(self, label, uid):
        self.path = ROOT + "/session/" + label
        super().__init__(bus, self.path)
        self.uid = uid
        user = dbus.Struct((dbus.UInt32(uid), dbus.ObjectPath(ROOT + "/user/x")))
        self.now = {
            "Id": label,
            "User": user,
            "Seat": seat("seat0"),
            "Active": True,
            "Remote": False,
            "Class": "user",
            "LockedHint": False,
            "Timestamp": dbus.UInt64(1),
            "Leader": dbus.UInt32(1),
        }

    @dbus.service.method(PROPERTIES, in_signature="s", out_signature="a{sv}")
    def GetAll(self, _interface):
        return self.now

    @dbus.service.signal(PROPERTIES, signature="sa{sv}as")
    def PropertiesChanged(self, _interface, changed, _invalid):
        pass

    @dbus.service.signal(SESSION, signature="")
    def Lock(self):
        pass

    def set(self, key, value):
        self.now[key] = value
        self.PropertiesChanged(SESSION, {key: value}, [])


class Manager(dbus.service.Object):
    @dbus.service.method(NAME + ".Manager", out_signature="a(susso)")
    def ListSessions(self):
        return [
            (label, dbus.UInt32(s.uid), "somebody", s.now["Seat"][0], dbus.ObjectPath(s.path))
            for label, s in sessions.items()
        ]

    @dbus.service.signal(NAME + ".Manager", signature="so")
    def SessionNew(self, label, path):
        pass

    @dbus.service.signal(NAME + ".Manager", signature="so")
    def SessionRemoved(self, label, path):
        pass

    @dbus.service.signal(NAME + ".Manager", signature="b")
    def PrepareForSleep(self, begins):
        pass


manager = Manager(bus, ROOT)


def order(_source, _condition):
    words = sys.stdin.readline().split()
    match words:
        case ["add", label, uid]:
            sessions[label] = Session(label, int(uid))
            manager.SessionNew(label, sessions[label].path)
        case ["remove", label]:
            gone = sessions.pop(label)
            gone.remove_from_connection()
            manager.SessionRemoved(label, gone.path)
        case ["set", label, key, value]:
            sessions[label].set(key, value == "true")
        case ["text", label, key, value]:
            sessions[label].set(key, value)
        case ["seat", label, *name]:
            sessions[label].set("Seat", seat(" ".join(name)))
        case ["lock", label]:
            sessions[label].Lock()
        case ["sleep", value]:
            manager.PrepareForSleep(value == "true")
        case _:
            sys.exit("unknown order")
    print("done", flush=True)
    return True


GLib.io_add_watch(sys.stdin, GLib.IO_IN | GLib.IO_HUP, order)
print("done", flush=True)
GLib.MainLoop().run()
