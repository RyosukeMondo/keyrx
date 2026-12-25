#!/bin/sh
# The window talks to the unit keyrx@NAME of the user when that is set up, whose
# socket is not in the usual place. KEYRX_SOCKET wins.
name=$(id -un)
socket=/run/keyrx-$name/control.sock
if [ -z "${KEYRX_SOCKET:-}" ] && { [ -e "/etc/keyrx/$name.conf" ] || [ -S "$socket" ]; }; then
    export KEYRX_SOCKET="$socket"
fi
exec /usr/lib/keyrx-app/keyrx-app "$@"
