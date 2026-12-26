# Read by start.command and stop.command. All of the trial is in two places of
# this user: the app and one folder.
app="$HOME/Applications/keyrx service.app"
folder="$HOME/.local/state/keyrx-trial"
keyrx() {
    "$app/Contents/MacOS/keyrx" --socket "$folder/control.sock" \
        --profiles "$folder/profiles" --state "$folder/state" "$@"
}
mapped() { hidutil property --get UserKeyMapping; }
