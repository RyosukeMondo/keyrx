#!/bin/sh
# Five minutes with real keys. It ends by itself after ten, or with
# stop.command. The app is beside this file (../bundle.sh puts it there).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
. "$here/common.sh"
if [ -d "$app" ]; then
    echo "前の試用が残っています。先に stop.command を開いてください。"; exit 1
fi
mkdir -p "$HOME/Applications" "$folder/profiles"
cp -R "$here/keyrx service.app" "$app"
cp "$here/trial.toml" "$folder/profiles/trial.toml"

open -g -n "$app" --args --socket "$folder/control.sock" \
    --profiles "$folder/profiles" --state "$folder/state" run --all-keyboards
# Whatever happens to this window, the trial ends.
echo $$ > "$folder/number"
nohup sh -c '. "$1/common.sh"; sleep 600; [ "$(cat "$folder/number")" = "$2" ] && keyrx stop' \
    end "$here" $$ >/dev/null 2>&1 &

n=0
until keyrx status >/dev/null 2>&1; do
    n=$((n + 1)); [ $n -lt 50 ] || { echo "keyrx が始まりません。stop.command を開いてください。"; exit 1; }
    sleep 0.2
done
echo "1. 開いた設定画面（アクセシビリティ）の一覧に、Finder の「keyrx service」をドラッグして、オンにします。"
echo "   （入力監視の許可は要りません。求められたら断ってください）"
open -R "$app"
open "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
echo "   オンにしたら、ここで Enter を押してください。"
read -r _
echo
until keyrx --json status | grep -q '"mode":"remapping"'; do
    echo "   「Keep it?」と出たら、15 秒のあいだに y と Enter を押すと、試す設定が残ります。押さなければ元に戻ります。"
    keyrx profiles use trial || true
    keyrx --json status | grep -q '"mode":"remapping"' && break
    echo "   残りませんでした。もう一度始めるには Enter、やめるには control + C のあと、stop.command。"
    read -r _
done
# The rules can be on while macOS gives no keyboard: its permission is missing.
n=0
until keyrx devices | grep -q " in use"; do
    n=$((n + 1)); [ $n -lt 25 ] || { echo "まだ、どのキーボードも使えていません。アクセシビリティの「keyrx service」がオンかを見てください。"; break; }
    sleep 0.2
done
echo
echo "2. 手順書のとおりにキーを試します。10分たつと、ひとりでに終わります。"
echo "   困ったら: 左右の control と esc を一緒に、または esc だけを 5 秒。"
keyrx status || true
