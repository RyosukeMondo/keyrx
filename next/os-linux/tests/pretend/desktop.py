"""As much of the notification service of a desktop as keyrx asks for, on the
bus given as argument. Prints what it is asked to show or to take away."""

import sys

import dbus
import dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib

NAME = "org.freedesktop.Notifications"

DBusGMainLoop(set_as_default=True)
bus = dbus.bus.BusConnection(sys.argv[1])
name = dbus.service.BusName(NAME, bus)


class Desktop(dbus.service.Object):
    latest = 6

    @dbus.service.method(NAME, in_signature="susssasa{sv}i", out_signature="u")
    def Notify(self, app, old, icon, title, body, actions, hints, timeout):
        self.latest = old or self.latest + 1
        shape = (len(actions), int(hints["urgency"]), int(timeout))
        print(f"{app}|{self.latest}|{title}|{body}|{shape}", flush=True)
        return self.latest

    @dbus.service.method(NAME, in_signature="u")
    def CloseNotification(self, number):
        print(f"close {number}", flush=True)


desktop = Desktop(bus, "/org/freedesktop/Notifications")
print("done", flush=True)
GLib.MainLoop().run()
