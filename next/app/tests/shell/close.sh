#!/bin/sh
# The real window with a change that is not applied: closing it asks first.
# close.sh PROGRAM ; run by look.sh.
set -eu
shot() { import -window root "$SHOTS/$1.png"; }
key() { for k in "$@"; do xdotool key "$k"; sleep 0.25; done; }
alive() { echo "$1: $(kill -0 $program 2>/dev/null && echo there || echo gone)"; }
window() { xdotool search --onlyvisible --name '^keyrx$'; }
cc -o "$SHOTS/quit" "$(dirname "$0")/quit.c" -lX11
"$1" & program=$!
sleep 5
xdotool windowfocus "$(window)"; sleep 1
key Caps_Lock Escape
"$SHOTS/quit" "$(window)"; sleep 1; shot close-1-asked; alive "asked"
key Return; sleep 1; shot close-2-stayed; alive "not closed"
"$SHOTS/quit" "$(window)"; sleep 1
key Tab Return; sleep 1; alive "closed all the same"
"$1" & program=$!
sleep 5
"$SHOTS/quit" "$(window)"; sleep 1; alive "nothing to lose"
