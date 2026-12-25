#!/bin/sh
# The user of smoke/inside.sh.
set -eu
folder=/run/keyrx-tester
export HOME=/home/tester LANG=C.UTF-8 WEBKIT_DISABLE_DMABUF_RENDERER=1
export KEYRX_PROFILES="$folder/profiles" KEYRX_STATE="$folder/state"
unset KEYRX_SOCKET
/opt/node/bin/node /src/next/app/tests/shell/service.ts "$folder" 15 >/tmp/service.log 2>&1 &
service=$!
for _ in $(seq 100); do [ -S "$folder/control.sock" ] && break; sleep 0.1; done
[ -S "$folder/control.sock" ] || { cat /tmp/service.log; echo "FAIL: no pretend service"; exit 1; }
cat >/tmp/window.sh <<'WINDOW'
keyrx-app >/tmp/app.log 2>&1 &
app=$!
id=
for _ in $(seq 100); do
    id=$(xdotool search --onlyvisible --name '^keyrx$' 2>/dev/null | head -1)
    [ -n "$id" ] && break
    sleep 0.2
done
[ -n "$id" ] || { cat /tmp/app.log; echo "FAIL: no window"; exit 1; }
sleep 8
kill -0 "$app" || { cat /tmp/app.log; echo "FAIL: the window ended"; exit 1; }
xprop -id "$id" WM_CLASS
import -window root /out/app.png
kill "$app"
WINDOW
timeout 90 xvfb-run -a -s '-screen 0 1200x820x24' dbus-run-session -- sh /tmp/window.sh
kill "$service"
echo "asked of the pretend service:"
head -20 /tmp/service.log
