#!/bin/sh
# SPDX-License-Identifier: MIT OR AGPL-3.0-or-later
# Compiles keyrxmark.sys on Linux. It is not signed, so no normal Windows loads
# it, and nothing here installs it.
#
#   build.sh PACKAGES OUT
#
# PACKAGES holds three unpacked NuGet packages of the same version:
# microsoft.windows.wdk.x64, microsoft.windows.sdk.cpp.x64, microsoft.windows.sdk.cpp.
# Their licence allows building drivers with them, not passing them on: never commit them.
# Needs clang-cl, lld-link, llvm-rc (LLVM 19); set LLVM=-19 where they have that ending.
set -eu
packages=$1 out=$2
here=$(cd "$(dirname "$0")" && pwd)
wdk=$packages/microsoft.windows.wdk.x64/c
sdk=$packages/microsoft.windows.sdk.cpp/c
kit=10.0.28000.0 kmdf=1.25 llvm=${LLVM:-}
mkdir -p "$out"

include="$wdk/Include/$kit/km $wdk/Include/wdf/kmdf/$kmdf $sdk/Include/$kit/shared
$wdk/Include/$kit/km/crt $wdk/Include/$kit/shared"

# The headers name each other with other capitals than the files have.
{
    printf '{"version":0,"case-sensitive":"false","roots":['
    comma=
    for dir in $include; do
        printf '%s{"type":"directory","name":"%s","contents":[' "$comma" "$dir"
        comma=
        for file in "$dir"/*.h; do
            printf '%s{"type":"file","name":"%s","external-contents":"%s"}\n' "$comma" "${file##*/}" "$file"
            comma=,
        done
        printf ']}'
    done
    printf ']}'
} >"$out/capitals.yaml"

flags=
for dir in $include; do flags="$flags /imsvc $dir"; done

# KMDF 1.25 loads on Windows 10 1803 and later. A driver built for a newer KMDF
# than Windows has does not load, and that would be a dead keyboard.
# shellcheck disable=SC2086
"clang-cl$llvm" /nologo /c /W4 /WX /O2 /Oi /GS /guard:cf /kernel /Zl /Z7 --target=x86_64-pc-windows-msvc \
    -Xclang -ivfsoverlay -Xclang "$out/capitals.yaml" \
    /D_AMD64_ /D_WIN64 /DAMD64 /D_WIN32_WINNT=0x0A00 /DWINVER=0x0A00 /DNTDDI_VERSION=0x0A000005 \
    /DKMDF_VERSION_MAJOR=1 /DKMDF_VERSION_MINOR=25 /DDEPRECATE_DDK_FUNCTIONS=1 \
    $flags ${EXTRA:-} "/Fo$out/driver.obj" "$here/driver.c"

"llvm-rc$llvm" /nologo /C 65001 /I "$sdk/Include/$kit/um" /I "$sdk/Include/$kit/shared" /I "$here" \
    /FO "$out/keyrxmark.res" "$here/keyrxmark.rc"

# lld marks a driver for terminal servers, and keeps notes of Microsoft's library as sections that nobody may read. The
# linker of Microsoft does neither, and Windows does not load such a file: test/check_sys.py.
"lld-link$llvm" /nologo /WX /driver /tsaware:no \
    /merge:.retplne=.rdata /merge:_guard_check_icall_=.rdata /merge:_guard_dispatch_icall_=.rdata \
    /subsystem:native,10.0 /entry:FxDriverEntry /nodefaultlib /machine:x64 \
    /nxcompat /dynamicbase /guard:cf /release /Brepro /debug "/pdb:$out/keyrxmark.pdb" /pdbaltpath:keyrxmark.pdb \
    /section:INIT,ERD "/out:$out/keyrxmark.sys" "$out/driver.obj" "$out/keyrxmark.res" \
    "/libpath:$wdk/Lib/$kit/km/x64" "/libpath:$wdk/Lib/wdf/kmdf/x64/$kmdf" \
    ntoskrnl.lib hal.lib wdfdriverentry.lib wdfldr.lib bufferoverflowfastfailk.lib

python3 -I "$here/test/check_sys.py" "$out/keyrxmark.sys"
cp "$here/keyrxmark.inf" "$out/"
sha256sum "$out/keyrxmark.sys"
