#!/bin/sh
# Runs as root in a throwaway container: see ../deb-roundtrip.sh.
set -eu
export DEBIAN_FRONTEND=noninteractive
fail() { echo "FAIL: $*"; exit 1; }
quiet() { "$@" >/tmp/log 2>&1 || { tail -30 /tmp/log; fail "$*"; }; }

service=/dist/keyrx-service_${VERSION}_amd64.deb
app=/dist/keyrx-app_${VERSION}_amd64.deb
# What is installed first: these, or (FROM_LAST=1) the packages built before.
first_service=$service
first_app=$app
if [ "$FROM_LAST" = 1 ]; then
    first_service=/last/keyrx-service_${VERSION}_amd64.deb
    first_app=/last/keyrx-app_${VERSION}_amd64.deb
fi

autostart=/etc/xdg/autostart/keyrx-apps.desktop
switched_off=0

# What the desktop session starts, and what keeps a change to it.
autostart_is_there() {
    for f in "$autostart" /usr/share/applications/keyrx-apps.desktop; do
        [ -f "$f" ] || fail "$1: no $f"
    done
    for f in "$autostart" /etc/xdg/autostart/keyrx-tray.desktop; do
        dpkg-query -W -f '${Conffiles}\n' keyrx-service | grep -q " $f " || fail "$1: $f is not a conffile"
    done
    quiet keyrx apps --help
    quiet keyrx-tray --help
    quiet keyrx-setup --help
    # For a user who has allowed nothing, the sign ends at once.
    quiet su alice -c 'timeout 5 keyrx-tray --at-sign-in'
}

# Everything the packages need is there before the first look, so that only
# keyrx's own files differ afterwards.
prepare() {
    quiet apt-get update
    quiet apt-get install -y systemd udev
    for deb in "$service" "$app"; do
        depends=$(dpkg-deb -f "$deb" Depends | sed 's/keyrx-service ([^)]*), *//')
        quiet apt-get satisfy -y --no-install-recommends "$depends"
    done
    useradd --create-home alice
    mkdir -p /home/alice/.config/keyrx-next/profiles /etc/systemd/system/multi-user.target.wants
    printf 'version = 1\n\n[[keyboard]]\nmatch = "*"\n\n[keyboard.keys]\nCapsLock = "Escape"\n' \
        >/home/alice/.config/keyrx-next/profiles/first.toml
    chown -R alice:alice /home/alice/.config
}

# The old program as its installer and unit leave it, with a package of the
# name the old releases used.
old_set_up() {
    mkdir -p /tmp/old/DEBIAN /tmp/old/usr/local/bin /tmp/old/usr/share/doc/keyrx /etc/keyrx \
        /etc/udev/rules.d
    printf '#!/bin/sh\necho old daemon\n' >/tmp/old/usr/local/bin/keyrx_daemon
    chmod 755 /tmp/old/usr/local/bin/keyrx_daemon
    echo old >/tmp/old/usr/share/doc/keyrx/README.md
    printf 'Package: keyrx\nVersion: 1.1.0-1\nArchitecture: amd64\nMaintainer: old <old@invalid>\nDescription: old keyrx\n' \
        >/tmp/old/DEBIAN/control
    quiet dpkg-deb --build /tmp/old /tmp/old.deb
    quiet dpkg -i /tmp/old.deb
    cp /old/systemd/keyrx.service /etc/systemd/system/
    cp /old/udev/99-keyrx.rules /etc/udev/rules.d/
    echo old-config >/etc/keyrx/config.krx
    groupadd --system keyrx
    useradd --system --gid keyrx --no-create-home keyrx
    # The old rule names this group; its installer makes it.
    groupadd --system uinput
}

# The unit cannot start without them.
both_groups() {
    for group in keyrx uinput; do
        getent group "$group" >/dev/null || fail "$1: no group $group"
    done
}

# Every path, the contents of what a user or the old program owns, and groups.
look() {
    find / -xdev \( -path /proc -o -path /sys -o -path /dev -o -path /tmp -o -path /run \
        -o -path /var/lib/dpkg -o -path /var/lib/apt -o -path /var/cache -o -path /var/log \
        -o -path /etc/ld.so.cache -o -path /etc/.pwd.lock -o -name 'group-' -o -name 'gshadow-' \
        -o -name mimeinfo.cache -o -name icon-theme.cache \) -prune -o -print | sort
    find /home /etc/keyrx /usr/local /etc/udev/rules.d /etc/systemd/system -type f -exec sha256sum {} + \
        2>/dev/null | sort
    getent group | sort
}

nothing_runs() {
    ! find /etc/systemd /usr/lib/systemd -path '*.wants/keyrx@*' | grep -q . ||
        fail "installing enabled the service"
    state=$(systemctl is-enabled keyrx@alice.service 2>/dev/null || true)
    [ "$state" = disabled ] || fail "keyrx@alice is '$state', not disabled"
    ! pgrep -x keyrx >/dev/null 2>&1 || fail "keyrx runs"
}

install_and_check() {
    quiet apt-get install -y --no-install-recommends "$first_service" "$first_app"
    grep -q 'changes no key yet' /tmp/log || fail "the postinst did not say what comes next"
    if [ "$OLD" = 1 ]; then grep -q 'older keyrx' /tmp/log || fail "no word about the old rule"; fi
    nothing_runs
    [ "$FROM_LAST" = 1 ] || autostart_is_there "install"
    [ "$FROM_LAST" = 1 ] || both_groups "install"
    [ "$(keyrx --version)" = "keyrx $VERSION" ] || fail "keyrx --version"
    su alice -c 'keyrx profiles check first' >/tmp/log 2>&1 || { cat /tmp/log; fail "profiles check"; }
    out=$(systemd-analyze verify keyrx@alice.service 2>&1) || { echo "$out"; fail "systemd-analyze"; }
    if echo "$out" | grep -i keyrx@; then fail "systemd-analyze has something to say"; fi
    echo "installed; nothing enabled or running; keyrx $VERSION; unit verified"
}

# What an administrator does by following the README, and what the service keeps.
user_sets_up() {
    mkdir -p /etc/keyrx /var/lib/keyrx-alice
    echo 'KEYRX_KEYBOARD="Some Keyboard"' >/etc/keyrx/alice.conf
    echo '{}' >/var/lib/keyrx-alice/kept.json
    quiet systemctl enable keyrx@alice.service
    # The administrator switches `keyrx apps` off for everybody.
    [ ! -f "$autostart" ] || { echo Hidden=true >>"$autostart" && switched_off=1; }
}

user_data_is_there() {
    for f in /home/alice/.config/keyrx-next/profiles/first.toml /etc/keyrx/alice.conf \
        /var/lib/keyrx-alice/kept.json; do
        [ -f "$f" ] || fail "$1 lost $f"
    done
}

upgrade() {
    for deb in "$service" "$app"; do
        rm -rf /tmp/next
        quiet dpkg-deb -R "$deb" /tmp/next
        sed -i "s/^Version: .*/Version: $VERSION.1/; s/keyrx-service (= [^)]*)/keyrx-service (= $VERSION.1)/" \
            /tmp/next/DEBIAN/control
        quiet dpkg-deb --root-owner-group --build /tmp/next "/tmp/next-$(basename "$deb")"
    done
    quiet apt-get install -y --no-install-recommends /tmp/next-*.deb
    user_data_is_there "the upgrade"
    [ -L /etc/systemd/system/multi-user.target.wants/keyrx@alice.service ] ||
        fail "the upgrade lost the user's enable"
    both_groups "the upgrade"
    autostart_is_there "the upgrade"
    [ "$switched_off" = 0 ] || grep -q '^Hidden=true' "$autostart" ||
        fail "the upgrade switched keyrx apps on again"
    [ ! -e /usr/lib/keyrx-app ] || fail "the upgrade left the old place of the window"
    grep -q '^SupplementaryGroups=input keyrx uinput$' /usr/lib/systemd/system/keyrx@.service ||
        fail "the unit is not the new one"
    echo "upgraded: settings and the user's enable kept"
}

prepare
[ "$OLD" = 0 ] || old_set_up
look >/tmp/before
install_and_check
user_sets_up
upgrade
quiet apt-get remove -y keyrx-app keyrx-service
[ ! -e /usr/bin/keyrx ] && [ ! -e /usr/bin/keyrx-tray ] && [ ! -e /usr/bin/keyrx-app ] || fail "remove left programs"
user_data_is_there "remove"
grep -qx TryExec=/usr/bin/keyrx "$autostart" ||
    fail "remove: the conffile is gone, or would start what is not there"
echo "removed: settings kept"
quiet apt-get purge -y keyrx-app keyrx-service
look >/tmp/after
if ! diff /tmp/before /tmp/after; then fail "not as it was before the install"; fi
if [ "$OLD" = 1 ]; then
    dpkg -s keyrx | grep -q 'Status: install ok installed' || fail "the old package is gone"
    [ "$(keyrx_daemon)" = "old daemon" ] || fail "the old program is gone"
fi
echo "purged: the system is as before; the user's profiles are there"
