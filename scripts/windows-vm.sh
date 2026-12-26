#!/usr/bin/env bash
# windows-vm.sh: the Windows test VM of keyrx. See vagrant/windows/README.md.
#
#   windows-vm.sh install ISO [--sha256 SUM]   once: install Windows from the ISO (path on the VM host); password on stdin
#   windows-vm.sh up [--offline]               start and wait until it answers
#   windows-vm.sh stop                         shut Windows down
#   windows-vm.sh status
#   windows-vm.sh snapshot NAME | snapshots | restore NAME      shut Windows down first
#   windows-vm.sh copy FROM... TO              one side is in the VM: copy a.sys b.inf vm:C:/drv/   copy vm:C:/x.log .
#   windows-vm.sh run [--desktop|--admin-desktop] COMMAND       PowerShell; over ssh, or on the visible desktop
#   windows-vm.sh session ssh|desktop|admin-desktop             one connection for many commands: vagrant/windows/session.ps1
#   windows-vm.sh keys press kbd1 shift+a      emulated USB and PS/2 keyboards: windows-vm.sh keys list
#   windows-vm.sh keys play kbd1 +spc 150 +kp_4 -kp_4 -spc      down, wait 150 ms, down, up, up: in one call
#   windows-vm.sh keys type ps2 - <FILE        the text from standard input, so a password is in no list of processes
#   windows-vm.sh screenshot FILE.png
#   windows-vm.sh test-signing                 let this Windows load test-signed drivers
#   windows-vm.sh destroy --yes                delete the disk and all snapshots (the ISO stays)
#
# KEYRX_VM_NESTED=1 with every `up`: Windows can switch on memory integrity (for the driver tests).
# With KEYRX_VM_HOST=NAME everything happens on that machine, through ssh. Without it, here.
set -euo pipefail

readonly IMAGE=keyrx-winvm CONTAINER=keyrx-winvm NETWORK=keyrx-winvm
readonly STATE=$HOME/.local/share/keyrx-vm
# Below 32768: above it Linux gives the same port to any outgoing connection, and then the VM does not start.
readonly PORT=${KEYRX_VM_PORT:-22522}
# VM 8 GB; QEMU itself gets 1 GB more; 4 GB must stay available on the machine (entry.sh watches it, too), beside what
# others there are known to take yet: KEYRX_VM_RESERVE_MB.
readonly CONTAINER_MB=9216 KEEP_FREE_MB=$((4096 + ${KEYRX_VM_RESERVE_MB:-0}))
# 26300.9457 (26H2) CLIENTENTERPRISEEVAL ja-jp, 8,434,176,000 bytes. Computed from the file that Microsoft's server
# sent on 2026-12-25; we found no published sum, so it could not be compared.
readonly ISO_SHA256=8fb2cc19c8aee87a688c1cb73e726816c01f0c6ee9a17bb2fb73e4533837e698
SOURCE=$(cd "$(dirname "${BASH_SOURCE[0]}")/../vagrant/windows" && pwd)
readonly SOURCE

die() { echo "windows-vm: $*" >&2; exit 1; }
running() { [ -n "$(docker ps -q --filter "name=^$CONTAINER\$")" ]; }
installed() { [ -e "$STATE/installed" ]; }
need_running() { running || die "the VM is off: windows-vm.sh up"; }
check_name() { [[ $1 =~ ^[A-Za-z0-9._-]+$ ]] || die "a snapshot name has only letters, digits and . _ -"; }

# ---- another machine

# shellcheck disable=SC2029  # the paths are meant to be put in here, not over there
remote() {
  local host=$1 there=.local/share/keyrx-vm/src
  shift
  # For the quick ones, which come often and need `up` before, the script is there already.
  case ${1:-} in keys | run | screenshot) ;; *)
    ssh -n "$host" "mkdir -p $there/scripts $there/vagrant"
    rsync -a --delete --exclude=__pycache__ "$SOURCE" "$host:$there/vagrant/"
    rsync -a "${BASH_SOURCE[0]}" "$host:$there/scripts/" ;;
  esac
  case ${1:-} in
    copy) shift; remote_copy "$host" "$there" "$@" ;;
    screenshot)
      [ $# = 2 ] || die "screenshot FILE.png"
      on_host "$host" "$there" screenshot .local/share/keyrx-vm/run/shot.png
      rsync "$host:.local/share/keyrx-vm/run/shot.png" "$2" ;;
    *) on_host "$host" "$there" "$@" ;;
  esac
}

# shellcheck disable=SC2029
on_host() {
  local host=$1 there=$2
  shift 2
  ssh "$host" "KEYRX_VM_RESERVE_MB=${KEYRX_VM_RESERVE_MB:-0} KEYRX_KEY_MS=${KEYRX_KEY_MS:-20} KEYRX_VM_NESTED=${KEYRX_VM_NESTED:-0} \
    $there/scripts/windows-vm.sh $(printf '%q ' "$@")"
}

# shellcheck disable=SC2029
remote_copy() {
  local host=$1 there=$2 to=${*: -1} box
  local from=("${@:3:$#-3}")
  box=$(ssh "$host" 'mkdir -p .local/share/keyrx-vm && mktemp -d "$HOME/.local/share/keyrx-vm/copy.XXXXXX"')
  if [[ $to == vm:* ]]; then
    rsync -a "${from[@]}" "$host:$box/"
    ssh "$host" "$there/scripts/windows-vm.sh copy $box/* $(printf '%q' "$to")"
  else
    on_host "$host" "$there" copy "${from[@]}" "$box/"
    rsync -a "$host:$box/*" "$to"
  fi
  ssh "$host" "rm -r $box"
}

# ---- container

build_image() {
  docker build -q --build-arg "HOST_UID=$(id -u)" -t "$IMAGE" "$SOURCE" >/dev/null
}

# In the slice of the user, where the other work of the user runs, because a weight counts only among neighbours: this
# container gives way to everything else there.
container_options() {
  printf '%s\n' --init --cap-drop ALL --security-opt no-new-privileges --pids-limit 512 \
    --memory "${CONTAINER_MB}m" --memory-swap "${CONTAINER_MB}m" --cpus 4 \
    --cpu-shares 10 --cgroup-parent "user-$(id -u).slice" -v "$STATE:/state" \
    -e "KEYRX_VM_NESTED=${KEYRX_VM_NESTED:-0}" -e TZ=Asia/Tokyo  # Windows takes the clock of the machine for local time
}

# A tool in the image, beside a VM that is off.
tool() {
  local options
  mapfile -t options < <(container_options)
  docker run --rm "${options[@]}" --network none "$IMAGE" "$@"
}

check_memory() {
  local free
  free=$(awk '/^MemAvailable:/ {print int($2 / 1024)}' /proc/meminfo)
  ((free >= CONTAINER_MB + KEEP_FREE_MB)) ||
    die "$free MB available; the VM needs $CONTAINER_MB MB and $KEEP_FREE_MB MB must stay for others"
}

start() {
  local options closed=
  running && return
  [ -w /dev/kvm ] || die "no access to /dev/kvm"
  check_memory
  docker network inspect "$NETWORK" >/dev/null 2>&1 || docker network create "$NETWORK" >/dev/null
  mapfile -t options < <(container_options)
  # The last one is kept after its end, for `docker logs`.
  docker rm "$CONTAINER" >/dev/null 2>&1 || true
  docker run -d --name "$CONTAINER" "${options[@]}" --stop-timeout 300 \
    --device /dev/kvm --group-add "$(stat -c %g /dev/kvm)" --network "$NETWORK" -p "127.0.0.1:$PORT:2222" \
    "$@" "$IMAGE" >/dev/null
  # Offline: nothing may leave but answers to us.
  if [[ "$*" == *KEYRX_VM_OFFLINE=1* ]]; then closed='&& nft add rule inet fence out reject'; fi
  # Only this short-lived helper may touch the network settings of the container, not QEMU.
  docker run --rm --user 0 --cap-drop ALL --cap-add NET_ADMIN --network "container:$CONTAINER" "$IMAGE" \
    sh -c "nft -f /vm/fence.nft $closed" || { docker rm -f "$CONTAINER" >/dev/null; die "no fence around the VM, so no VM"; }
  docker exec "$CONTAINER" touch /tmp/fenced
}

wait_ready() {
  local minutes=$1 end=$((SECONDS + $1 * 60))
  until [[ $(guest 'Test-Path C:\keyrx-test-vm' 2>/dev/null) == *True* ]]; do
    running || die "the VM ended: docker logs $CONTAINER"
    ((SECONDS < end)) || die "no answer after $minutes minutes; look: windows-vm.sh screenshot FILE.png"
    sleep 5
  done
}

# Windows updates itself, so each start writes down which Windows it is: day, time, build.
note_build() {
  local build
  # shellcheck disable=SC2016  # PowerShell's variables
  build=$(guest '$v = Get-ItemProperty "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion"
    "$($v.CurrentBuild).$($v.UBR)"' | tr -d '\r')
  [ -n "$build" ] || die "Windows did not say its build number"
  echo "$(date '+%F %T') $build" >>"$STATE/builds.log"
  echo "Windows build $build"
}

stop() {
  running || return 0
  docker stop -t 300 "$CONTAINER" >/dev/null
}

# ---- Windows

# One connection for everything: the sshd of Windows (10.4) takes no new one while two others last.
SSH_OPTIONS=(-i "$STATE/ssh/id_ed25519" -o IdentitiesOnly=yes -o ConnectTimeout=5 -o LogLevel=ERROR
  -o ControlMaster=auto -o "ControlPath=$STATE/run/ssh-%C" -o ControlPersist=600 -o ServerAliveInterval=5
  -o StrictHostKeyChecking=accept-new -o "UserKnownHostsFile=$STATE/ssh/known_hosts")

encoded() { printf '%s' "$1" | iconv -t UTF-16LE | base64 -w0; }

# PowerShell text travels as base64, so no shell on the way changes its quotes. The exit code comes back.
guest() {
  local text="\$ProgressPreference = 'SilentlyContinue'; [Console]::OutputEncoding = [Text.Encoding]::UTF8
\$ok = \$true
try { & { $1
}; \$ok = \$? } catch { [Console]::Error.WriteLine(\$_); exit 1 }
if (\$LASTEXITCODE) { exit \$LASTEXITCODE }
if (-not \$ok) { exit 1 }"
  # shellcheck disable=SC2029
  ssh -n -p "$PORT" "${SSH_OPTIONS[@]}" tester@127.0.0.1 \
    "powershell -NoProfile -NonInteractive -EncodedCommand $(encoded "$text"); exit \$LASTEXITCODE"
}

run_in_guest() {
  local where=${1:-}
  case $where in --desktop | --admin-desktop) shift ;; esac
  [ $# -gt 0 ] || die "run [--desktop|--admin-desktop] COMMAND"
  need_running
  case $where in
    --desktop) guest "& C:\\keyrx-tools\\desktop.ps1 -Encoded $(encoded "$*")" ;;
    --admin-desktop) guest "& C:\\keyrx-tools\\desktop.ps1 -Elevated -Encoded $(encoded "$*")" ;;
    *) guest "$*" ;;
  esac
}

session() {
  local port
  case ${1:-} in ssh) port=52301 ;; desktop) port=52302 ;; admin-desktop) port=52303 ;; *) die "session ssh|desktop|admin-desktop" ;; esac
  need_running
  copy "$SOURCE/session.ps1" vm:C:/keyrx-tools/ </dev/null
  guest "& C:\\keyrx-tools\\session.ps1 -At $1" </dev/null >&2
  ssh -p "$PORT" "${SSH_OPTIONS[@]}" -W "127.0.0.1:$port" tester@127.0.0.1
}

copy() {
  local paths=() path
  [ $# -ge 2 ] || die "copy FROM... TO"
  [[ "$*" == *vm:* ]] || die "one side must be in the VM: vm:C:/folder/"
  need_running
  for path in "$@"; do paths+=("${path/#vm:/tester@127.0.0.1:}"); done
  scp -q -r -P "$PORT" "${SSH_OPTIONS[@]}" "${paths[@]}"
}

keys() {
  need_running
  local input=()
  if [ "${1:-} ${*: -1}" = "type -" ]; then input=(-i); fi
  docker exec "${input[@]}" -e "KEYRX_KEY_MS=${KEYRX_KEY_MS:-20}" "$CONTAINER" python3 /vm/keyboards.py "$@"
}

screenshot() {
  [ $# = 1 ] || die "screenshot FILE.png"
  keys shot /state/run/screen.png
  cp "$STATE/run/screen.png" "$1"
}

# ---- installing

make_seed() {
  local seed=$STATE/seed password=$1
  [ -e "$STATE/ssh/id_ed25519" ] || ssh-keygen -q -t ed25519 -N '' -C keyrx-test-vm -f "$STATE/ssh/id_ed25519"
  rm -rf "$seed" && mkdir -p "$seed"
  sed "s/@PASSWORD@/$password/" "$SOURCE/autounattend.xml" >"$seed/autounattend.xml"
  printf '%s\n' "$password" >"$seed/password.txt"
  cp "$SOURCE/guest-setup.ps1" "$SOURCE/privacy.ps1" "$SOURCE/desktop.ps1" "$SOURCE/whichkey.ps1" "$STATE/ssh/id_ed25519.pub" "$seed/"
  tool sh -c 'cp /opt/seed/openssh.msi /state/seed/ &&
    xorriso -as mkisofs -quiet -J -r -V KEYRXSEED -o /state/seed.iso /state/seed'
}

# The day on which the evaluation ends, from the minutes that the activated Windows has left (its EvaluationEndDate stays
# empty, 1601).
evaluation_end() {
  local minutes
  # shellcheck disable=SC2016  # PowerShell's variables
  minutes=$(guest 'foreach ($i in 1..60) {
      $w = Get-CimInstance SoftwareLicensingProduct -Filter "PartialProductKey IS NOT NULL" | Where-Object Name -like "Windows*"
      if ($w.LicenseStatus -eq 1 -and $w.GracePeriodRemaining -gt 0) { return $w.GracePeriodRemaining }
      Start-Sleep 5
    }' | tr -d '\r\n')
  [[ $minutes =~ ^[0-9]+$ ]] || die "Windows did not activate its evaluation, so its last day is not known"
  date -d "+$minutes minutes" +%F
}

install_windows() {
  local iso=${1:-} sum=$ISO_SHA256 password=
  [ -f "$iso" ] || die "install ISO [--sha256 SUM]; where to get it: vagrant/windows/README.md"
  if [ "${2:-}" = --sha256 ]; then sum=${3:?}; fi
  installed && die "Windows is there already: windows-vm.sh destroy --yes"
  running && die "an installation is running"
  check_memory
  [ -t 0 ] || read -r password || true
  [[ $password =~ ^[A-Za-z0-9]{16,64}$ ]] || die "the password of the new Windows comes on standard input: README.md"
  mkdir -p "$STATE/ssh" "$STATE/run" && chmod 700 "$STATE"
  echo "checking the ISO..."
  echo "$sum  $iso" | sha256sum -c --quiet - || die "this is not the expected ISO"
  build_image
  rm -rf "$STATE/vagrant" "$STATE/efivars.fd" "$STATE/tpm" "$STATE/ssh/known_hosts"
  [ "$iso" -ef "$STATE/windows.iso" ] || cp --reflink=auto "$iso" "$STATE/windows.iso"
  make_seed "$password"
  tool qemu-img create -q -f qcow2 /state/blank.qcow2 64G
  start -e KEYRX_VM_INSTALL=1
  echo "installing Windows; to look: windows-vm.sh screenshot FILE.png"
  wait_ready 120
  # Before the snapshot, so that no restore can begin the 90 days again.
  evaluation_end >"$STATE/last-day"
  stop
  rm -rf "$STATE/seed" "$STATE/seed.iso"
  touch "$STATE/installed"
  snapshot clean
  echo "installed; snapshot: clean"
}

# Not part of the installation: only for the tests of the driver. Take a snapshot before and after.
test_signing() {
  up
  guest 'bcdedit /set testsigning on'
  stop
  up
  guest '(Get-ItemProperty HKLM:\SYSTEM\CurrentControlSet\Control).SystemStartOptions' | grep TESTSIGNING ||
    die "Windows did not switch test signing on"
}

destroy() {
  [ "${1:-}" = --yes ] || die "this deletes the VM and its snapshots: destroy --yes"
  stop
  rm -rf "$STATE/vagrant" "$STATE/nvram" "$STATE/blank.qcow2" "$STATE/efivars.fd" "$STATE/tpm" \
    "$STATE/installed" "$STATE/last-day" "$STATE/builds.log" "$STATE/ssh/known_hosts"
}

# ---- snapshots: of the disk, the firmware variables and the TPM, while Windows is off

on_disk() { tool sh -c 'qemu-img snapshot "$@" /state/vagrant/machines/keyrx-test/qemu/vq_*/linked-box.img' - "$@"; }
has_snapshot() {
  local list
  list=$(on_disk -U -l) || die "cannot read the snapshots"
  grep -qxF -- "$1" <<<"$(awk 'NR > 2 {print $2}' <<<"$list")"
}

snapshot() {
  check_name "${1:-}"
  installed || die "Windows is not installed"
  stop
  has_snapshot "$1" && die "there is a snapshot $1 already"
  mkdir -p "$STATE/nvram/$1"
  cp -R "$STATE/efivars.fd" "$STATE/tpm" "$STATE/nvram/$1/"
  on_disk -c "$1"
}

restore() {
  check_name "${1:-}"
  has_snapshot "$1" || die "no snapshot $1: windows-vm.sh snapshots"
  stop
  on_disk -a "$1"
  rm -rf "$STATE/tpm"
  cp -R "$STATE/nvram/$1/." "$STATE/"
}

days_left() { echo $((($(date -d "$(cat "$STATE/last-day")" +%s) - $(date -d "$(date +%F)" +%s)) / 86400)); }

status() {
  if installed; then
    if running; then note_build; else echo "Windows build at the last start: $(tail -n 1 "$STATE/builds.log")"; fi
    echo "Windows: installed $(date -r "$STATE/installed" +%F), evaluation until $(cat "$STATE/last-day"): $(days_left) days left"
  else echo "Windows: not installed"; fi
  if running; then docker stats --no-stream --format 'VM: running, {{.MemUsage}}, CPU {{.CPUPerc}}' "$CONTAINER"
  else echo "VM: off"; fi
  [ ! -d "$STATE" ] || echo "disk: $(du -sh "$STATE" | cut -f1) in $STATE"
}

up() {
  local options=()
  installed || die "Windows is not installed: windows-vm.sh install ISO"
  (($(days_left) >= 0)) || die "the evaluation ended: delete the VM and the ISO (vagrant/windows/README.md)"
  if [ "${1:-}" = --offline ]; then options=(-e KEYRX_VM_OFFLINE=1); fi
  if ! running; then build_image; start "${options[@]}"; fi
  wait_ready 10
  note_build
}

main() {
  if [ -n "${KEYRX_VM_HOST:-}" ]; then remote "$KEYRX_VM_HOST" "$@"; return; fi
  local command=${1:-help}
  [ $# = 0 ] || shift
  case $command in
    install) install_windows "$@" ;;
    up | stop | status | snapshot | restore | copy | keys | screenshot | session | destroy) "$command" "$@" ;;
    snapshots) on_disk -U -l ;;
    test-signing) test_signing ;;
    run) run_in_guest "$@" ;;
    *) sed -n '2,/^set /{/^set /d;s/^# \{0,1\}//p}' "${BASH_SOURCE[0]}" ;;
  esac
}

main "$@"
