# keyrx as a service on Linux

These files are not installed by anything. As the administrator, for the user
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

- **The commands need the socket**: `export KEYRX_SOCKET=/run/keyrx-NAME/control.sock`,
  or that line without `export` in `~/.config/environment.d/keyrx.conf`.
- **Nothing happens at first.** Profiles are in `~/.config/keyrx-next/profiles`;
  `keyrx profiles use X` tries one for 15 s and `keyrx profiles keep` keeps it.
- **The plain keyboard back**: both Ctrl and Esc, or Esc alone for 3 s. Also
  `systemctl stop keyrx@NAME`.
- **Not together with the old daemon** on the same keyboard: only one program
  can hold it.
- **More than one keyboard**: `systemctl edit keyrx@NAME`, an empty `ExecStart=`
  and then one with several `--device`, or `--all-keyboards`.
- The right to read keyboards belongs to the service alone. Do not put NAME into
  the groups `input` or `keyrx`: then every program of NAME could read or type
  keys.
- To run it by hand without the unit the same two rights are needed.
