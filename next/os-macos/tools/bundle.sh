#!/bin/sh
# Builds "keyrx service.app", which macOS can list under Accessibility by its
# name. bundle.sh FOLDER [IDENTITY]
#
# Without an identity of `security find-identity -v -p codesigning` it is signed
# ad hoc. macOS then knows the program by its bytes: after every new build the
# permission has to be given again.
set -eu
[ $# -ge 1 ] || { echo "say the folder for the app" >&2; exit 2; }
mkdir -p "$1"
out=$(cd "$1" && pwd)
identity=${2:--}
cd "$(dirname "$0")/../../.."
target=${CARGO_TARGET_DIR:-target}
version=$(cargo metadata --no-deps --format-version 1 |
    python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"] == "keyrx-os-macos"))')
# Paths of this Mac stay out of the program.
export RUSTFLAGS="--remap-path-prefix=$PWD=/keyrx --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo \
--remap-path-prefix=$(rustc --print sysroot)=/rust"
cargo build --release --locked -p keyrx-os-macos --bin keyrx-macos

app="$out/keyrx service.app"
mkdir -p "$app/Contents/MacOS"
# A new file, not new bytes in the old one: macOS ends a program whose file changes.
cp "$target/release/keyrx-macos" "$app/Contents/MacOS/keyrx.new"
mv -f "$app/Contents/MacOS/keyrx.new" "$app/Contents/MacOS/keyrx"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleIdentifier</key><string>org.keyrx.service</string>
    <key>CFBundleName</key><string>keyrx service</string>
    <key>CFBundleExecutable</key><string>keyrx</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$version</string>
    <key>LSMinimumSystemVersion</key><string>13.0</string>
    <key>LSBackgroundOnly</key><true/>
</dict>
</plist>
PLIST
plutil -lint -s "$app/Contents/Info.plist"
codesign --force --sign "$identity" --identifier org.keyrx.service "$app"
codesign --verify --strict "$app"
echo "$app"
