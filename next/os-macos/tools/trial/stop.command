#!/bin/sh
# Takes the trial back: the service, its permission, its files. It says at the
# end whether the keyboard is as it was.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
. "$here/common.sh"
if [ ! -d "$app" ]; then echo "試用は残っていません。"; exit 0; fi
keyrx stop || true
sleep 1
# Only the permission of this one program.
tccutil reset Accessibility org.keyrx.service || true
now=$(mapped)
if [ "$now" = "$(cat "$folder/mapping-before" 2>/dev/null)" ]; then
    echo "キーの割り当ては、始める前と同じです。"
else
    echo "キーの割り当てが、始める前と違います。Mac を再起動すると元に戻ります。"
fi
rm -r "$app" "$folder"
echo "終わりました。keyrx の app、許可、設定を消しました。"
