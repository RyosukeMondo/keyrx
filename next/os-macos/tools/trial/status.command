#!/bin/sh
# What keyrx says now, on the screen and in result.txt beside this file. No key
# that was typed is in it.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
. "$here/common.sh"
{ date; keyrx status || true; keyrx devices || true; } 2>&1 | tee -a "$here/result.txt"
