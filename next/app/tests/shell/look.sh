#!/bin/sh
# Inside the container of next/app/Dockerfile: shows the real window on a
# screen without a monitor. look.sh FOLDER COMMAND... ; COMMAND can use
# xdotool and `shot NAME`.
set -eu
folder=$1; shift
export KEYRX_SOCKET="$folder/control.sock" KEYRX_PROFILES="$folder/profiles" KEYRX_STATE="$folder/state"
export KEYRX_EDITOR="$(dirname "$0")/editor.sh $folder/opened {file} {line}" HOME="$folder" SHOTS="$folder"
export WEBKIT_DISABLE_DMABUF_RENDERER=1 LANG=C.UTF-8 PATH="$(dirname "$0"):$PATH"
exec xvfb-run -s '-screen 0 1200x820x24' dbus-run-session -- "$@"
