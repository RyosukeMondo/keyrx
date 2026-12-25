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

1. Find the exact name of your keyboard:

       keyrx devices

2. Tell the service which one, then start it (not yet at every boot):

       sudo mkdir -p /etc/keyrx
       echo 'KEYRX_KEYBOARD="the exact name"' | sudo tee /etc/keyrx/$USER.conf
       sudo systemctl start keyrx@$USER

3. Let the `keyrx` command find the service (the window does this by itself):

       export KEYRX_SOCKET=/run/keyrx-$USER/control.sock

   To keep it, put the line without `export`, with your name written out, into
   `~/.config/environment.d/keyrx.conf`, and sign in again.

## First profile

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

When it has worked for a while: `sudo systemctl enable keyrx@$USER`.

## Who can read your keys

Only the service reads keyboards. Do not add yourself to the groups `input` or
`keyrx`: then every program of yours could read or type keys. A recording (for
`keyrx why`) begins only when you hold Enter and Space; while it runs, every
program of yours can ask for it.

## The old keyrx_daemon

This package does not touch it: other program, unit, folders and socket names.

- Do not run both on one keyboard.
- If the old one installed `/etc/udev/rules.d/99-keyrx.rules`, that rule gives
  `/dev/uinput` to the group `uinput` and the new service cannot open it. Keep
  the old rule and give the service that group too:

      sudo systemctl edit keyrx@$USER
      # add:
      #   [Service]
      #   SupplementaryGroups=uinput

## Uninstall

    sudo apt remove keyrx-app keyrx-service    # keeps your settings
    sudo apt purge keyrx-service               # also the choice of keyboard

Your profiles in `~/.config/keyrx-next` stay in both cases; delete them yourself
if you want.

## Source and licence

GNU AGPL version 3 or later. SOURCE beside this file says where the source of
exactly this version is; THIRD-PARTY-LICENSES lists what else is inside.
