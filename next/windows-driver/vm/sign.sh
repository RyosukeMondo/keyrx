#!/bin/sh
# SPDX-License-Identifier: MIT OR AGPL-3.0-or-later
# Gives a built driver a self-made TEST signature and puts the folder for the VM
# together. Only a Windows with test signing on and Secure Boot off loads it.
#
#   sign.sh BUILT KEYS OUT
#
# BUILT is the OUT of build.sh; KEYS is a folder outside every repository, the
# key is made there at the first run. Whoever has the key can make drivers that
# the VM trusts. Needs openssl, osslsigncode, python3.
set -eu
built=$1 keys=$2 out=$3
here=$(cd "$(dirname "$0")" && pwd)
subject='keyrx test signature' # lib.ps1 finds the certificate by it
umask 077
mkdir -p "$keys" "$out"

dir=$(cd "$keys" && pwd -P) target=$(cd "$out" && pwd -P)
case $target/ in "$dir"/*) nested=1 ;; *) nested= ;; esac
case $dir/ in "$target"/*) nested=1 ;; esac
[ -z "$nested" ] || { echo "sign.sh: KEYS and OUT must be apart; OUT goes into the VM, the key must not" >&2; exit 1; }
while :; do
    [ ! -e "$dir/.git" ] || { echo "sign.sh: $keys is inside a repository; the key must not be" >&2; exit 1; }
    [ "$dir" != / ] || break
    dir=$(dirname "$dir")
done

if [ ! -s "$keys/test.key" ] || ! openssl x509 -in "$keys/test.pem" -noout -checkend 604800 >/dev/null 2>&1; then
    openssl req -x509 -newkey rsa:3072 -sha256 -nodes -days 365 -subj "/CN=$subject" \
        -addext 'basicConstraints=critical,CA:FALSE' -addext 'keyUsage=critical,digitalSignature' \
        -addext 'extendedKeyUsage=critical,codeSigning' \
        -keyout "$keys/test.key" -out "$keys/test.pem" 2>/dev/null
    echo "new test key in $keys"
fi

sign() {
    rm -f "$2"
    osslsigncode sign -h sha256 -certs "$keys/test.pem" -key "$keys/test.key" -n "$subject" -in "$1" -out "$2" >/dev/null
    osslsigncode verify -CAfile "$keys/test.pem" "$2" >"$work/verify" 2>&1 || { cat "$work/verify"; exit 1; }
}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
sign "$built/keyrxmark.sys" "$work/keyrxmark.sys"
cp "$built/keyrxmark.inf" "$work/"

python3 -I "$here/catalog.py" "$work/unsigned.cat" "$work/keyrxmark.inf" "$work/keyrxmark.sys"
sign "$work/unsigned.cat" "$work/keyrxmark.cat"

cp "$work/keyrxmark.sys" "$work/keyrxmark.inf" "$work/keyrxmark.cat" "$here/keyrx-vm.ps1" "$here/lib.ps1" \
    "$here/windows.ps1" "$here/README.md" "$here/../vm-tests.md" "$out/"
openssl x509 -in "$keys/test.pem" -outform DER -out "$out/keyrx-test.cer"
chmod 755 "$out" && chmod 644 "$out"/* # nothing secret in it, unlike KEYS
(cd "$out" && sha256sum keyrxmark.sys keyrxmark.inf keyrxmark.cat keyrx-test.cer)
