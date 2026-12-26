# Read by start.command and stop.command. All of the trial is in two places of
# this user: the app and one folder.
app="$HOME/Applications/keyrx service.app"
folder="$HOME/.local/state/keyrx-trial"
keyrx() {
    "$app/Contents/MacOS/keyrx" --socket "$folder/control.sock" \
        --profiles "$folder/profiles" --state "$folder/state" "$@"
}
# How many keyboards have CapsLock as F20 (0x70000006F), which keyrx sets.
borrowed() {
    set_now=$(hidutil property --matching '{"PrimaryUsagePage":1,"PrimaryUsage":6}' \
        --get UserKeyMapping) || { echo "?"; return; }
    printf '%s\n' "$set_now" | grep -c 30064771183 || true
}
runs() { pgrep -f "$app/Contents/MacOS/keyrx" >/dev/null; }
