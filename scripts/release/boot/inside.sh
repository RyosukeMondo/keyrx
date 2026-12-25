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
mkdir -p /etc/keyrx
echo "KEYRX_KEYBOARD=\"$NAME\"" >/etc/keyrx/alice.conf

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

uinput_of keyrx
starts "with our rule"
echo "--- keyrx status"
cat /tmp/status
pid=$(systemctl show -p MainPID --value "$unit")
for group in input keyrx uinput; do
    gid=$(getent group "$group" | cut -d: -f3)
    grep '^Groups:' "/proc/$pid/status" | grep -qw "$gid" || fail "the service is not in $group"
done
echo "started: active, keyrx status answers, in input, keyrx and uinput"

# Longer than WatchdogSec=30: the service keeps telling systemd that it lives.
sleep 40
[ "$(systemctl is-active "$unit")" = active ] || fail "not active after 40 s"
[ "$(systemctl show -p NRestarts --value "$unit")" = 0 ] || fail "systemd started it again"
echo "after 40 s: active, never restarted"

uinput_of uinput
starts "with the older rule"
echo "started with /dev/uinput owned by the group uinput"

# The check of the check: a group the unit is not in has to stop it.
groupadd --system otherrule
uinput_of otherrule
if systemctl restart "$unit" 2>/dev/null; then fail "it started without the right to uinput"; fi
journalctl -u "$unit" --no-pager | grep -q 'group `otherrule`' || fail "the error names no group"
echo "a third group: does not start, and the journal names the group"
