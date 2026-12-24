#!/bin/sh
# The real window opens a script and asks for the editor. script.sh PROGRAM
# KEYS-TO-THE-SCRIPT X Y, the place of the button for the editor.
set -eu
shot() { import -window root "$SHOTS/$1.png"; }
"$1" & program=$!
sleep 4
xdotool mousemove 165 23 click 1; sleep 0.7; shot 6-profiles
xdotool key --delay 200 ${2:-Tab}; sleep 1; shot 7-script
xdotool mousemove ${3:-0} ${4:-0} click 1; sleep 1; shot 8-asked
cat "$SHOTS/opened" 2>/dev/null || true
kill $program
