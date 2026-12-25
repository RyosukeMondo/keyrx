#!/bin/sh
# SPDX-License-Identifier: MIT OR AGPL-3.0-or-later
# Gives a built driver a self-made TEST signature and puts the folder for the VM
# together. Only a Windows with test signing on and Secure Boot off loads it.
#
#   sign.sh PACKAGES BUILT KEYS OUT
#
# PACKAGES as in build.sh (for makecat.exe, run by Wine); BUILT is the OUT of
# build.sh; KEYS is a folder outside every repository, the key is made there at
# the first run. Whoever has the key can make drivers that the VM trusts.
set -eu
packages=$1 built=$2 keys=$3 out=$4
here=$(cd "$(dirname "$0")" && pwd)
makecat=$packages/microsoft.windows.sdk.cpp/c/bin/10.0.28000.0/x64/makecat.exe
subject='keyrx test signature' # lib.ps1 finds the certificate by it
umask 077
mkdir -p "$keys" "$out"

dir=$(cd "$keys" && pwd -P)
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

# The catalog names both files by their hash. OSAttr: Windows 10 and later, x64.
printf '%s\r\n' '[CatalogHeader]' 'Name=unsigned.cat' 'CatalogVersion=2' 'HashAlgorithms=SHA256' \
    'EncodingType=0x00010001' 'CATATTR1=0x10010001:OSAttr:2:10.0' '[CatalogFiles]' \
    '<hash>keyrxmark.inf=keyrxmark.inf' '<hash>keyrxmark.sys=keyrxmark.sys' >"$work/keyrxmark.cdf"
(cd "$work" && WINEPREFIX="$work/wine" wine "$makecat" -v keyrxmark.cdf >"$work/makecat" 2>&1) ||
    { cat "$work/makecat"; exit 1; }
[ -s "$work/unsigned.cat" ] || { cat "$work/makecat"; echo "sign.sh: no catalog was made" >&2; exit 1; }
sign "$work/unsigned.cat" "$work/keyrxmark.cat"

cp "$work/keyrxmark.sys" "$work/keyrxmark.inf" "$work/keyrxmark.cat" "$here/keyrx-vm.ps1" "$here/lib.ps1" \
    "$here/windows.ps1" "$here/README.md" "$here/../vm-tests.md" "$out/"
openssl x509 -in "$keys/test.pem" -outform DER -out "$out/keyrx-test.cer"
(cd "$out" && sha256sum keyrxmark.sys keyrxmark.inf keyrxmark.cat keyrx-test.cer)
