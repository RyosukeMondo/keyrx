#!/bin/sh
# Root in a booted container: see ../boot-smoke.sh. NODE is the pretend
# keyboard, NAME what it is called.
set -eu
export DEBIAN_FRONTEND=noninteractive
unit=keyrx@alice.service
fail() {
    echo "FAIL: $*"
    systemctl status "$unit" --no-pager 2>&1 | tail -20
    journalctl -u "$unit" --no-pager 2>&1 | tail -20
    exit 1
}

apt-get install -y -qq --no-install-recommends "/dist/keyrx-service_${VERSION}_amd64.deb" \
    >/tmp/apt.log 2>&1 || { tail -20 /tmp/apt.log; exit 1; }
useradd --create-home alice

# What udev would do (it does not run here), on the container's own nodes.
chgrp input "$NODE" && chmod 660 "$NODE"
# uinput_of GROUP: as the rule that wins leaves /dev/uinput.
uinput_of() { chgrp "$1" /dev/uinput && chmod 660 /dev/uinput; }

starts() {
    systemctl reset-failed "$unit" 2>/dev/null || true
    systemctl restart "$unit" || fail "$1: the unit does not start"
    [ "$(systemctl is-active "$unit")" = active ] || fail "$1: not active"
    su alice -c 'keyrx status' >/tmp/status 2>&1 || { cat /tmp/status; fail "$1: keyrx status"; }
}

conf=/etc/keyrx/alice.conf
# Without the right to /dev/uinput the service cannot start: nothing may stay.
chown root:root /dev/uinput
if keyrx-setup --user alice "$NAME" >/tmp/setup 2>&1; then fail "setup: a service that cannot start"; fi
grep -q 'nothing was changed' /tmp/setup || { cat /tmp/setup; fail "setup: what it says"; }
[ ! -e "$conf" ] && ! systemctl is-enabled -q "$unit" || fail "setup: something stayed"
echo "setup: a start that fails leaves everything as it was"

uinput_of keyrx
if keyrx-setup --user alice 'no such' >/tmp/setup 2>&1; then fail "setup: a keyboard that is not there"; fi
grep -qF "$NAME" /tmp/setup || fail "setup: it does not name the keyboards"
# A name of several lines would put its own settings into the environment of the
# service, which may read keyboards.
if keyrx-setup --user alice "$NAME
LD_PRELOAD=/home/alice/evil.so" >/tmp/setup 2>&1; then fail "setup: a name of two lines"; fi
[ ! -e "$conf" ] || fail "setup: wrote a name of two lines"
if su alice -c keyrx-setup >/tmp/setup 2>&1; then fail "setup: works without an administrator"; fi
# As from sudo: only for the user who asks. One keyboard: it has no question.
if SUDO_UID=$(id -u alice) keyrx-setup --user root >/tmp/setup 2>&1; then fail "setup: for another user"; fi
SUDO_UID=$(id -u alice) keyrx-setup "$NAME" >/tmp/setup 2>&1 || { cat /tmp/setup; fail "setup"; }
cat /tmp/setup
systemctl is-active -q "$unit" && systemctl is-enabled -q "$unit" || fail "setup: not active and enabled"
first=/home/alice/.config/keyrx-next/profiles/my-keys.toml
[ "$(stat -c %U:%a "$first")" = alice:600 ] || fail "setup: the first layout"
su alice -c 'keyrx profiles check my-keys' || fail "setup: the first layout is wrong"
# It was started by hand, without `enable`: a setup that fails leaves it running.
systemctl disable -q "$unit"
chown root:root /dev/uinput
if keyrx-setup --user alice "$NAME" >/tmp/setup 2>&1; then fail "setup: cannot start"; fi
uinput_of keyrx
systemctl restart "$unit" || fail "setup: after a failure the old settings do not start"
keyrx-setup --user alice --off
[ ! -e /etc/keyrx ] && ! systemctl is-enabled -q "$unit" && ! systemctl is-active -q "$unit" ||
    fail "setup --off: something stayed"
[ -e "$first" ] || fail "setup --off: took the layout"
# What somebody added to the file stays through both.
mkdir -p /etc/keyrx && echo 'RUST_LOG=info' >"$conf"
keyrx-setup --user alice "$NAME" >/dev/null && keyrx-setup --user alice --off >/dev/null
[ "$(cat "$conf")" = RUST_LOG=info ] || fail "setup: changed the other lines"
keyrx-setup --user alice "$NAME" >/dev/null || fail "setup again"
echo "setup: one step on, one step off"

starts "with our rule"
echo "--- keyrx status"
cat /tmp/status
pid=$(systemctl show -p MainPID --value "$unit")
for group in input keyrx uinput; do
    gid=$(getent group "$group" | cut -d: -f3)
    grep '^Groups:' "/proc/$pid/status" | grep -qw "$gid" || fail "the service is not in $group"
done
echo "started: active, keyrx status answers, in input, keyrx and uinput"

# With a profile it takes the keyboard: the unit's device rules let it read it
# and make its own one. No key is pressed, so nothing comes out of that.
profiles=/home/alice/.config/keyrx-next/profiles
printf 'version = 1\n\n[[keyboard]]\nmatch = "*"\n\n[keyboard.keys]\nCapsLock = "Escape"\n' \
    >"$profiles/first.toml"
# `use` stays for the trial; `keep` is said from a second program.
su alice -c 'keyrx profiles use first' >/tmp/use 2>&1 &
sleep 2
su alice -c 'keyrx profiles keep' >/tmp/status 2>&1 ||
    { cat /tmp/use /tmp/status; fail "profiles keep"; }
held() {
    su alice -c 'keyrx status' >/tmp/status 2>&1
    grep -q '^keyboards  *1 held' /tmp/status || { cat /tmp/status; fail "$1: keyboard not held"; }
}
sleep 1
held "with our rule"
echo "--- keyrx status"
cat /tmp/status

# Longer than WatchdogSec=30: the service keeps telling systemd that it lives.
sleep 40
[ "$(systemctl is-active "$unit")" = active ] || fail "not active after 40 s"
[ "$(systemctl show -p NRestarts --value "$unit")" = 0 ] || fail "systemd started it again"
echo "after 40 s: active, never restarted"

uinput_of uinput
starts "with the older rule"
sleep 1
held "with the older rule"
echo "started and held the keyboard with /dev/uinput owned by the group uinput"

# The check of the check: a group the unit is not in has to stop it.
groupadd --system otherrule
uinput_of otherrule
if systemctl restart "$unit" 2>/dev/null; then fail "it started without the right to uinput"; fi
journalctl -u "$unit" --no-pager | grep -q 'group `otherrule`' || fail "the error names no group"
echo "a third group: does not start, and the journal names the group"
