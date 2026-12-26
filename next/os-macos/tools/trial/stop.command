#!/bin/sh
# Takes the trial back: the service, its permission, its files. It says at the
# end whether the keyboard is as it was.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
. "$here/common.sh"
if [ ! -d "$app" ]; then echo "試用は残っていません。"; exit 0; fi
keyrx stop || true
# Its permission is taken only when it is gone: a tap without one could hold up
# every key.
n=0
while runs; do
    n=$((n + 1))
    [ $n -ne 30 ] || pkill -f "$app/Contents/MacOS/keyrx" || true
    [ $n -ne 60 ] || pkill -9 -f "$app/Contents/MacOS/keyrx" || true
    if [ $n -gt 80 ]; then
        echo "keyrx が終わりません。何も消していません。Mac を再起動してください。"; exit 1
    fi
    sleep 0.1
done
# Only the permission of this one program.
tccutil reset Accessibility org.keyrx.service || true
case "$(borrowed)" in
    0) echo "caps lock は、元のキーに戻っています。" ;;
    "?") echo "caps lock が元に戻ったかを、確かめられませんでした。効かない時は Mac を再起動してください。" ;;
    *) echo "caps lock が、まだ keyrx の借りたままです。Mac を再起動すると元に戻ります。" ;;
esac
rm -r "$app" "$folder"
echo "終わりました。keyrx の app、許可、設定を消しました。"
