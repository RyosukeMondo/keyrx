# keyrx as a service on Linux

The package `keyrx-service` installs these files and `keyrx-setup` does the rest in one
step. Without the package, as the administrator, for the user
NAME (a build is `cargo build --release -p keyrx-os-linux`):

    install -m 755 target/release/keyrx /usr/local/bin/keyrx
    install -m 644 keyrx.sysusers       /etc/sysusers.d/keyrx.conf
    install -m 644 70-keyrx.rules       /etc/udev/rules.d/70-keyrx.rules
    install -m 644 keyrx@.service       /etc/systemd/system/keyrx@.service
    systemd-sysusers && udevadm control --reload && udevadm trigger /dev/uinput
    mkdir -p /etc/keyrx
    echo 'KEYRX_KEYBOARD="the exact name"' > /etc/keyrx/NAME.conf   # keyrx devices
    systemctl daemon-reload && systemctl start keyrx@NAME

`systemctl enable keyrx@NAME` only after it has worked for a while.

- **The commands find the service by themselves**: first
  `/run/keyrx-NAME/control.sock` (this unit), then
  `$XDG_RUNTIME_DIR/keyrx-next/control.sock` (`keyrx run` by hand). With `--socket` or
  `KEYRX_SOCKET` only that place counts. An error names the places tried.
- **An older `99-keyrx.rules` can stay.** Its rule comes last and gives
  `/dev/uinput` to the group `uinput`, so the unit is in that group, too, and the
  old daemon goes on working. Another rule with yet another group: the start
  error names the file and the two lines to add.
- **Nothing happens at first.** Profiles are in `~/.config/keyrx-next/profiles`;
  `keyrx profiles use X` tries one for 15 s and `keyrx profiles keep` keeps it.
- **The plain keyboard back**: both Ctrl and Esc, or Esc alone for 5 s (for
  keyboards without a right Ctrl; another key that is stuck does not matter,
  pressing one does). `keyrx status` and the journal say that it happened, and
  `keyrx resume` uses the keyboard again. Also `systemctl stop keyrx@NAME`.
- **Not together with the old daemon** on the same keyboard: only one program
  can hold it. A second keyrx leaves the keyboards of the first one alone, also
  after they were pulled out and plugged in again.
- **More than one keyboard**: `systemctl edit keyrx@NAME`, an empty `ExecStart=`
  and then one with several `--device`, or `--all-keyboards`.
- **Who can listen.** The right to read keyboards belongs to the service alone.
  Do not put NAME into the groups `input` or `keyrx`: then every program of NAME
  could read or type keys. No program can begin a recording by itself: somebody
  has to hold Enter and Space on the keyboard for a second. keyrx
  itself shows a notice on the screen that names the program: **do not hold these
  keys because another window tells you to**. Only that program can read the
  recording, which ends with it, or after 10 minutes. `keyrx status` says who
  records, `keyrx record off` ends and forgets it, and so do the key Pause, a
  locked screen and another user in front. The notice needs a desktop with a
  notification service (GNOME, KDE, dunst, ...); without one `keyrx record` says
  that nothing was shown.
- **A locked screen** is known from logind. GNOME and KDE tell it; a small screen
  locker often does not, unless it is started by `loginctl lock-session`. Then
  let it run `keyrx lock`. Without logind nothing can be recorded, unless
  `--record-without-logind` is given.
- **Rules for one program** (`app = "firefox"`) need `keyrx apps` in the desktop
  session. `keyrx-apps.desktop` starts it, and names `/usr/bin/keyrx`, where the .deb has it. For
  the path above, and the second line for KDE only:

      sed 's|/usr/bin/|/usr/local/bin/|' keyrx-apps.desktop > /etc/xdg/autostart/keyrx-apps.desktop
      cp /etc/xdg/autostart/keyrx-apps.desktop /usr/share/applications/

  KDE compares that path with the program that asks, so a wrong one means no names. For sway or i3:
  `exec keyrx apps`. `keyrx apps --show` prints the name of each window you go to.
  With `--without-kde` in `Exec` it does not use the protocol of KDE, which can break
  with an update of KDE.
  **What that opens on KDE**: KWin tells the windows only to programs it was told of. With this file
  every program of the user can start `keyrx apps --show` and learn the name of the program
  in front, never a title. On X11 and the other desktops any program can ask anyway.
  `keyrx status` names the program that tells it to the service.
  GNOME on Wayland tells it to nobody; there these rules are off, those with
  `app = "!firefox"`, too, and `keyrx status` says so.
- **The sign "K" and the settings page** (`keyrx-tray`, built with the page inside by
  `scripts/release/build.sh`) and `keyrx-setup` expect the places of the package,
  `/usr/bin` and `/usr/share`.
- To run it by hand without the unit the same two rights are needed.

## Away with it again

The keyboard is plain as soon as the first line is done; if the keyboard itself
does not work, both Ctrl and Esc come first.

    systemctl disable --now keyrx@NAME
    rm /etc/systemd/system/keyrx@.service /etc/udev/rules.d/70-keyrx.rules
    rm /etc/sysusers.d/keyrx.conf /usr/local/bin/keyrx
    rm -f /etc/xdg/autostart/keyrx-apps.desktop /usr/share/applications/keyrx-apps.desktop
    rm -r /etc/keyrx /var/lib/keyrx-NAME      # the choice of keyboard, the kept profile
    systemctl daemon-reload && udevadm control --reload && udevadm trigger /dev/uinput
    groupdel keyrx                            # and uinput, if nothing else uses it

What stays are the profiles in `~/.config/keyrx-next`; they are yours.
