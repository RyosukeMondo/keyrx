"""As much of a panel with small pictures (StatusNotifierWatcher) as keyrx asks
for, on the bus given as argument. Says "here NAME" when a sign comes. A line
"menu" on the input prints its menu, "click TEXT" chooses an entry of it."""

import json
import sys

import dbus
import dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib

WATCHER = "org.kde.StatusNotifierWatcher"
ITEM = "org.kde.StatusNotifierItem"
MENU = "com.canonical.dbusmenu"
PROPERTIES = "org.freedesktop.DBus.Properties"

DBusGMainLoop(set_as_default=True)
bus = dbus.bus.BusConnection(sys.argv[1])
name = dbus.service.BusName(WATCHER, bus)
signs = []


class Panel(dbus.service.Object):
    @dbus.service.method(WATCHER, in_signature="s", sender_keyword="sender")
    def RegisterStatusNotifierItem(self, service, sender=None):
        signs.append(sender)
        print("here", flush=True)

    @dbus.service.method(PROPERTIES, in_signature="ss", out_signature="v")
    def Get(self, interface, key):
        return self.GetAll(interface)[key]

    @dbus.service.method(PROPERTIES, in_signature="s", out_signature="a{sv}")
    def GetAll(self, interface):
        return {"IsStatusNotifierHostRegistered": True, "ProtocolVersion": dbus.Int32(0),
                "RegisteredStatusNotifierItems": dbus.Array(signs, signature="s")}


def sign(interface, path):
    return dbus.Interface(bus.get_object(signs[-1], path), interface)


def entries():
    place = sign(PROPERTIES, "/StatusNotifierItem").Get(ITEM, "Menu")
    _, (_, _, children) = sign(MENU, place).GetLayout(0, -1, dbus.Array([], signature="s"))
    return place, children


def texts(children):
    found = []
    for _, properties, inner in children:
        if properties.get("type") == "separator":
            continue
        found.append([str(properties.get("label", "")), bool(properties.get("enabled", True)),
                      texts(inner)])
    return found


def asked(source, _):
    line = source.readline()
    if not line:
        loop.quit()
        return False
    what, _, text = line.strip().partition(" ")
    place, children = entries()
    if what == "click":
        number = next(n for n, properties, _ in children if properties.get("label") == text)
        sign(MENU, place).Event(number, "clicked", dbus.Int32(0), dbus.UInt32(0))
        print("done", flush=True)
    else:
        sizes = [[int(w), int(h), len(data)]
                 for w, h, data in sign(PROPERTIES, "/StatusNotifierItem").Get(ITEM, "IconPixmap")]
        print(json.dumps({"menu": texts(children), "pictures": sizes}, ensure_ascii=False), flush=True)
    return True


panel = Panel(bus, "/StatusNotifierWatcher")
GLib.io_add_watch(sys.stdin, GLib.IO_IN | GLib.IO_HUP, asked)
print("done", flush=True)
loop = GLib.MainLoop()
loop.run()
