# keyrx on Linux

keyrx changes what keys do: layers, tap or hold, rules per keyboard.
Japanese: README.ja.md.

**Installing changes no key.** Nothing runs until you choose a keyboard and
start the service yourself.

## Emergency: get the plain keyboard back

- Hold **both Ctrl keys and Esc** together, or
- hold **Esc alone for 5 seconds** (for keyboards without a right Ctrl).

`keyrx resume` uses the keyboard again. `sudo systemctl stop keyrx@$USER` stops
the service. If keyrx crashes or freezes, the keyboard is plain within seconds.

## Install

Debian, Ubuntu 22.04 and later:

    sudo apt install ./keyrx-service_VERSION_amd64.deb
    sudo apt install ./keyrx-app_VERSION_amd64.deb      # the window, optional

From the tar archives, see system/README.md in the service archive.

## Set up, for the user who is typing

Open **KeyRx** in the list of programs and give the password of an administrator
once. The service starts, now and at every boot, and the settings page opens in
the browser.

In a terminal it is one step, too (with several keyboards it asks which one):

    sudo keyrx-setup
    sudo keyrx-setup --off     # takes it back; your layouts stay

No group and no udev rule has to be changed.

## The "K" and the settings page

The page and the menu are those of Windows and macOS.

- A desktop with a tray (KDE, Xfce, Cinnamon, GNOME of Ubuntu, ...) shows the "K",
  also after the next sign-in.
- A desktop without one (GNOME as it comes): **KeyRx** in the list of programs opens
  the page; a right click on it has pause, resume, start and stop.

The `keyrx` command and the window find the service by themselves. `keyrx
status` says what it does.

## Writing a profile yourself

Make `~/.config/keyrx-next/profiles/first.toml`:

    version = 1

    [[keyboard]]
    match = "*"

    [keyboard.keys]
    CapsLock = "Escape"

Then:

    keyrx profiles check first
    keyrx profiles use first     # on trial for 15 seconds, goes back by itself
    keyrx profiles keep          # if it does what you want
    keyrx status

Examples are in `examples/` beside this file (in the .deb:
/usr/share/doc/keyrx-service/examples).

## Rules for one program

A rule can ask for the program in front (`app = "firefox"`). For that,
`keyrx apps` runs in your desktop session and tells your keyrx service the class
name of the front window's program. **Only the class name leaves it**, never a
window title, and it writes no file. `keyrx apps --show` prints the names, to
find the one for a rule; `keyrx status` says when such rules are off.

While the program in front is not known, no rule that asks for it works, not
even one for all programs but some (`app = "!game"`). For a key that shall do
something everywhere but in the game, write the rule for all programs and take
it back for the game:

    [keyboard.keys]
    CapsLock = "LCtrl"
    [[keyboard.when]]
    app = "game"
    [keyboard.when.keys]
    CapsLock = "CapsLock"

The package starts it at sign-in (`/etc/xdg/autostart/keyrx-apps.desktop`), for
every user of this computer. It works on X11, KDE, and the Wayland compositors
sway, labwc, Hyprland, river, Wayfire and niri. **GNOME on Wayland does not
support it**: there these rules are off. sway and i3 do not read the autostart
folder by themselves: put `exec keyrx apps` into their configuration.

To switch it off for yourself, from the next sign-in:

    mkdir -p ~/.config/autostart
    cp /etc/xdg/autostart/keyrx-apps.desktop ~/.config/autostart/
    echo Hidden=true >>~/.config/autostart/keyrx-apps.desktop
    pkill -u "$USER" -f 'keyrx apps$'      # and now

For everybody: add the line `Hidden=true` to the file in `/etc/xdg/autostart`;
an upgrade keeps it. (An `exec` line of sway or i3 you remove yourself.)

## Who can read your keys

Only the service reads keyboards. Do not add yourself to the groups
`uinput`, `input` or `keyrx`: with `uinput` every program you run can type for
you, with `input` or `keyrx` it can read or type every key.

A recording (for `keyrx why`) does not begin by itself: somebody has to hold
Enter and Space on the keyboard for a second. keyrx then shows a notice on the
screen that names the program. **Do not hold these keys because another window
tells you to.** Only that program can read the recording, which ends when the
program does, or after 10 minutes. `keyrx status` says who records;
`keyrx record off` ends the recording and forgets it, and so do the key Pause, a
locked screen and another user in front.

The notice needs a desktop with a notification service (GNOME, KDE, dunst, ...);
without one, `keyrx record` says that nothing was shown. GNOME and KDE tell
keyrx that the screen is locked. A small screen locker often does not, unless it
is started by `loginctl lock-session`: then let it run `keyrx lock`.

## The old keyrx_daemon

This package does not touch it: other program, unit, folders and socket names.

- Do not run both on one keyboard.
- Its rule `/etc/udev/rules.d/99-keyrx.rules` can stay. It gives `/dev/uinput`
  to the group `uinput`, and the service is in that group, too. If another rule
  gives `/dev/uinput` to a third group, the error at the start names the file and
  the lines to add.

## Uninstall

    sudo apt remove keyrx-app keyrx-service    # keeps your settings
    sudo apt purge keyrx-service               # also the choice of keyboard

Your profiles in `~/.config/keyrx-next` stay in both cases; delete them yourself
if you want.

## Source and licence

GNU AGPL version 3 or later. SOURCE beside this file says where the source of
exactly this version is; THIRD-PARTY-LICENSES lists what else is inside.
