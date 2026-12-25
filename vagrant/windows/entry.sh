#!/usr/bin/env bash
# Main process of the container: the container lives as long as Windows does, and `docker stop` shuts Windows down.
set -euo pipefail

starting=
shut_down() {
  # `vagrant up` is several processes and holds a lock until the last is gone: end the whole group, then halt.
  if [ -n "$starting" ]; then kill -- "-$starting" 2>/dev/null || true; wait "$starting" || true; fi
  for _ in 1 2 3 4 5; do vagrant halt && break; sleep 2; done
  exit 0
}
trap shut_down TERM INT

# windows-vm.sh closes the way to private networks (fence.nft) from outside; nothing starts before that.
until [ -e /tmp/fenced ]; do sleep 0.2; done

mkdir -p /state/run /state/tpm
[ -e /state/efivars.fd ] || cp /usr/share/OVMF/OVMF_VARS_4M.fd /state/efivars.fd
swtpm socket --tpm2 --tpmstate dir=/state/tpm --ctrl type=unixio,path=/tmp/tpm.sock --terminate --daemon

if [ "${KEYRX_VM_INSTALL:-}" = 1 ]; then python3 /vm/keyboards.py boot-cd & fi
setsid vagrant up &
starting=$!
wait "$starting"
starting=

while pgrep -x qemu-system-x86 >/dev/null; do
  sleep 2 &
  wait $!
done
