#!/usr/bin/env bash
# Sourced by package-linux.sh: the layout and control files of the Debian
# packages.
# shellcheck disable=SC2154

# The newest glibc symbol any of the files asks for.
glibc_of() {
    local f
    for f in "$@"; do objdump -T "$f"; done |
        grep -o 'GLIBC_[0-9.]*' | sed 's/GLIBC_//' | sort -uV | tail -1
}

within_glibc() {
    [ -n "$1" ] || die "cannot read the glibc version of the programs"
    [ "$(printf '%s\n%s\n' "$1" "$GLIBC_MAX" | sort -V | tail -1)" = "$GLIBC_MAX" ] ||
        die "the programs need glibc $1, newer than the allowed $GLIBC_MAX (versions.env)"
}

# The unit, the udev rule and the group are the files of next/os-linux/system;
# only the place of the program and of the text differ in a package.
deb_service() { # payload root
    local payload=$1 root=$2 doc=$2/usr/share/doc/keyrx-service program unit
    mkdir -p "$root/usr/bin" "$root/usr/lib/systemd/system" "$root/usr/lib/udev/rules.d" \
        "$root/usr/lib/sysusers.d"
    while read -r _ program _; do cp "$payload/$program" "$root/usr/bin/"; done \
        < <(product_lines linux service)
    unit=$root/usr/lib/systemd/system/keyrx@.service
    sed -e 's|/usr/local/bin/keyrx|/usr/bin/keyrx|' \
        -e 's|/usr/local/share/doc/keyrx/|/usr/share/doc/keyrx-service/|' \
        "$payload/system/keyrx@.service" >"$unit"
    grep -q '^ExecStart=/usr/bin/keyrx run ' "$unit" || die "the unit starts keyrx from elsewhere"
    ! grep -q /usr/local "$unit" || die "the unit still names /usr/local"
    cp "$payload/system/70-keyrx.rules" "$root/usr/lib/udev/rules.d/"
    cp "$payload/system/keyrx.sysusers" "$root/usr/lib/sysusers.d/keyrx.conf"
    autostart "$payload/system/keyrx-apps.desktop" "$root"
    sign "$payload/system" "$root"
    cp -r "$payload/examples" "$doc/"
    cp "$payload/system/README.md" "$doc/README.by-hand.md"
    cp "$RELEASE_DIR"/linux/{postinst,prerm,postrm} "$root/DEBIAN/"
}

# `keyrx apps` with the desktop session, and where KDE looks for its rights. The
# file in /etc is a conffile: it outlives a removal, so TryExec is added for the
# session to pass over it then.
autostart() { # file root
    local etc=$2/etc/xdg/autostart share=$2/usr/share/applications
    mkdir -p "$etc" "$share"
    sed 's|^Exec=/usr/bin/keyrx apps$|TryExec=/usr/bin/keyrx\n&|' "$1" >"$etc/keyrx-apps.desktop"
    grep -q '^TryExec=' "$etc/keyrx-apps.desktop" || die "keyrx-apps.desktop starts keyrx from elsewhere"
    cp "$etc/keyrx-apps.desktop" "$share/"
    echo /etc/xdg/autostart/keyrx-apps.desktop >"$2/DEBIAN/conffiles"
}

# The sign "K", "KeyRx" in the list of programs, and the one permission.
sign() { # system root
    local share=$2/usr/share
    mkdir -p "$share/polkit-1/actions" "$share/polkit-1/rules.d" "$share/keyrx" \
        "$share/icons/hicolor/scalable/apps"
    cp "$1/keyrx-setup" "$2/usr/bin/"
    cp "$1/org.keyrx.setup.policy" "$share/polkit-1/actions/"
    cp "$1/keyrx-polkit.rules" "$share/polkit-1/rules.d/60-keyrx.rules"
    cp "$1/first-layout" "$share/keyrx/"
    cp "$1/org.keyrx.settings.desktop" "$share/applications/"
    cp "$1/org.keyrx.settings.svg" "$share/icons/hicolor/scalable/apps/"
    cp "$1/keyrx-tray.desktop" "$2/etc/xdg/autostart/"
    echo /etc/xdg/autostart/keyrx-tray.desktop >>"$2/DEBIAN/conffiles"
}

deb_app() { # payload root
    local payload=$1 root=$2 share=$2/usr/share
    mkdir -p "$root/usr/bin" "$share/applications" "$share/metainfo" \
        "$share/icons/hicolor/scalable/apps" "$share/icons/hicolor/128x128/apps"
    cp "$payload/keyrx-app" "$root/usr/bin/"
    cp "$payload/org.keyrx.app.desktop" "$share/applications/"
    cp "$payload/org.keyrx.app.metainfo.xml" "$share/metainfo/"
    cp "$payload/org.keyrx.app.svg" "$share/icons/hicolor/scalable/apps/"
    cp "$payload/org.keyrx.app.png" "$share/icons/hicolor/128x128/apps/"
}

# Sets depends, extra and description of a bundle.
deb_fields() { # bundle root
    local glibc
    if [ "$1" = service ]; then
        glibc=$(glibc_of "$2"/usr/bin/{keyrx,keyrx-tray,keyrx-lab})
        within_glibc "$glibc"
        depends="libc6 (>= $glibc), libgcc-s1"
        extra="Recommends: systemd, udev, pkexec | policykit-1, xdg-utils
Suggests: keyrx-app, zenity | kdialog"
        description="Description: keyboard remapper with layers and tap-hold (service)
 keyrx changes what keys do: layers, tap or hold, rules per keyboard. This is
 the service, its command line, the sign \"K\" among the small pictures of the
 desktop and the settings page. Installing it changes no key: you choose the
 keyboard once, with \"KeyRx\" in the list of programs or with keyrx-setup."
    else
        within_glibc "$(glibc_of "$2"/usr/bin/keyrx-app)"
        [ -s "$STAGE_DIR/linux/app.depends" ] || die "no dependencies of the app; build again"
        depends="keyrx-service (= $ver), $(cat "$STAGE_DIR/linux/app.depends")"
        extra=
        description="Description: keyboard remapper with layers and tap-hold (window)
 The window of keyrx: set up what keys do, try it, and see why a key came out
 as it did."
    fi
}

build_deb() { # bundle
    local bundle=$1 package=keyrx-$1 payload=$payloads/$1
    local root=$work/deb/$1 depends extra description doc
    doc=$root/usr/share/doc/$package
    mkdir -p "$root/DEBIAN" "$doc"
    "deb_$bundle" "$payload" "$root"
    cp "$payload"/{LICENSE,SOURCE,THIRD-PARTY-LICENSES,RUST-STD-COPYRIGHT.html,README.md,README.ja.md} "$doc/"
    {
        echo "keyrx is Copyright (c) the keyrx contributors."
        echo "License: AGPL-3.0-or-later. The full text follows; see also SOURCE."
        echo
        cat "$payload/LICENSE"
    } >"$doc/copyright"
    printf '%s (%s) unstable; urgency=medium\n\n  * See the release notes.\n\n -- keyrx contributors <noreply@keyrx.invalid>  %s\n' \
        "$package" "$ver" "$(date -u -R -d "@$SOURCE_DATE_EPOCH")" | gzip -9n >"$doc/changelog.gz"
    deb_fields "$bundle" "$root"
    cat >"$root/DEBIAN/control" <<CONTROL
Package: $package
Version: $ver
Architecture: amd64
Maintainer: keyrx contributors <noreply@keyrx.invalid>
Installed-Size: $(du -sk --apparent-size "$root/usr" | cut -f1)
Depends: $depends
${extra:+$extra
}Section: utils
Priority: optional
Homepage: $(sed -n 's/^homepage = "\(.*\)"$/\1/p' "$REPO/Cargo.toml" | head -1)
$description
CONTROL
    (cd "$root" && find usr -type f -print0 | LC_ALL=C sort -z | xargs -0 md5sum) >"$root/DEBIAN/md5sums"
    find "$root" -type d -exec chmod 755 {} +
    find "$root" -type f \( -path "$root/usr/share/*" -o -path "$root/DEBIAN/*" -o -path "$root/etc/*" \) \
        -exec chmod 644 {} +
    [ ! -d "$root/usr/lib/systemd" ] ||
        find "$root/usr/lib/systemd" "$root/usr/lib/udev" "$root/usr/lib/sysusers.d" -type f \
            -exec chmod 644 {} +
    for f in "$root"/DEBIAN/{postinst,prerm,postrm} "$root"/usr/bin/*; do
        [ ! -f "$f" ] || chmod 755 "$f"
    done
    find "$root" -exec touch -h -d "@$SOURCE_DATE_EPOCH" {} +
    dpkg-deb --root-owner-group -Zxz --build "$root" "$DIST_DIR/${package}_${ver}_amd64.deb" >/dev/null
    echo "${package}_${ver}_amd64.deb needs: $depends"
}
