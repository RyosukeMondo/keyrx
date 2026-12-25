#!/usr/bin/env bash
# Main process of the container: the container lives as long as Windows does, and `docker stop` shuts Windows down.
set -euo pipefail

starting=
shut_down() {
  # `vagrant up` is several processes and holds a lock until the last is gone: end the whole group, then halt.
  if kill -0 "$starting" 2>/dev/null; then kill -- "-$starting" 2>/dev/null || true; wait "$starting" || true; fi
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

# The machine has other work: when less than 4 GB are available there for 6 seconds, Windows is shut down.
short=0
while kill -0 "$starting" 2>/dev/null || pgrep -x qemu-system-x86 >/dev/null; do
  sleep 2 &
  wait $!
  if [ "$(awk '/^MemAvailable:/ {print $2}' /proc/meminfo)" -lt 4194304 ]; then short=$((short + 1)); else short=0; fi
  if [ "$short" -ge 3 ]; then
    echo "less than 4 GB available on the machine: shutting Windows down" >&2
    shut_down
  fi
done
wait "$starting"
