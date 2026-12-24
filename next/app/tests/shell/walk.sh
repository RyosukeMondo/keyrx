#!/bin/sh
# The real window, driven with keys only: CapsLock becomes Esc, one trial that
# nobody keeps and one that is kept. walk.sh PROGRAM ; run by look.sh.
set -eu
shot() { import -window root "$SHOTS/$1.png"; }
key() { for k in "$@"; do xdotool key "$k"; sleep 0.25; done; }
rule() { grep -c 'CapsLock = "Escape"' "$KEYRX_PROFILES/はじめて.toml" || true; }
"$1" & program=$!
sleep 4
xdotool windowfocus "$(xdotool search --onlyvisible --name '^keyrx$')"; sleep "${WAIT:-1}"
key Caps_Lock Escape; shot 1-changed
key a; key Caps_Lock; shot 2-tried
# From the field for trying back to the button that applies.
key shift+Tab shift+Tab shift+Tab shift+Tab; shot 3-on-the-button
key Return; sleep 1; shot 4-trial
echo "on trial: $(rule) rule in the file"
sleep "$2"; shot 5-back
echo "not kept: $(rule) rule in the file"
"$1" 2>&1 | grep already || true
xdotool search --onlyvisible --name '^keyrx$' windowclose; sleep 1
echo "closed: $(kill -0 $program 2>/dev/null && echo still running || echo gone)"
