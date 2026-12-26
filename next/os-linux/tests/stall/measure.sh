#!/usr/bin/env bash
# Measures keys that stay down, get lost or are typed twice for the other
# programs: a copy of one commit gets random sleeps around every call of a
# hand-over. Needs /dev/uinput and docker.
#
#   measure.sh [COMMIT]   HEAD if none; also commits before input/hands.rs
#   D=20000               the longest sleep in microseconds (0: none)
#   SEEDS="1 2 3"         one run for each
#   ROUNDS=6              of each run
#   LOAD=32               so many endless loops beside it
#   SHOWN=.               all lines, not only the numbers
#   MORE=FILE             a python file that changes the copy further (tracing)
set -euo pipefail
cd "$(dirname "$0")/../../../.."
mkdir -p target
snap=$(mktemp -d "$PWD/target/snap.XXXXXX")
trap 'rm -rf -- "$snap"' EXIT
# -m: the files are as new as the copy. With the times of the commit cargo would
# take what another commit left in the shared target folder for up to date.
git archive "${1:-HEAD}" | tar -xm -C "$snap"
cp next/os-linux/tests/stall/attack.rs "$snap/next/os-linux/tests/attack.rs"
python3 - "$snap" <<'P'
import os, sys
b = sys.argv[1] + '/'
def sub(p, pairs):
    s = open(b + p).read()
    for x, y in pairs:
        assert s.count(x) == 1, (p, x, s.count(x))
        s = s.replace(x, y)
    open(b + p, 'w').write(s)
d = 'crate::handover::delay();'
sub('next/os-linux/src/handover.rs', [('/// Takes a keyboard. Not', '''pub fn delay() {
    static MOST: std::sync::LazyLock<u64> = std::sync::LazyLock::new(|| std::env::var("D").ok().and_then(|v| v.parse().ok()).unwrap_or(0));
    if *MOST > 0 {
        let t = clock::now().wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 33;
        if t % 3 == 0 { std::thread::sleep(std::time::Duration::from_micros(t % *MOST)); }
    }
}

/// Takes a keyboard. Not''')])
# The same places in both shapes of the code.
back = ('        self.device.settle();\n        let _ = self.witness.read_all',
        d + ' self.device.settle(); ' + d + '\n let _ = self.witness.read_all')
sub('next/os-linux/src/input.rs', [('const fn held_up() {}', 'fn held_up() { crate::handover::delay(); }')])
if os.path.exists(b + 'next/os-linux/src/input/hands.rs'):
    sub('next/os-linux/src/input.rs', [('const fn at(_moment: Moment) {}',
        'fn at(moment: Moment) { crate::handover::delay(); let _ = moment; }')])
    hands = 'next/os-linux/src/input/hands.rs'
    text = open(b + hands).read()
    pairs = [
        ('        let read = self.witness.read_all(theirs);', d + '\n        let read = self.witness.read_all(theirs);\n' + d),
        ('            done.store', d + ' done.store'),
        ('            let Ok(held) = self.device', d + ' let Ok(held) = self.device'),
        ('            theirs.clear();', d + ' theirs.clear();'),
        back,
    ]
    # Newer code calls at() between the two, which has its delay already.
    if 'at(Moment::Free)' not in text:
        pairs.append(('            ungrab(fd);\n            let _ = stuck::release',
                      d + ' ungrab(fd); ' + d + '\n let _ = stuck::release'))
    sub(hands, pairs)
    s = open(b + hands).read()
    at = s.index('stuck::press(self.device.fd(), ')
    line = s.rindex('\n', 0, at) + 1
    end = s.index(';\n', at) + 1
    s = s[:line] + d + '\n' + s[line:end] + '\n' + d + s[end:]
    open(b + hands, 'w').write(s)
else:
    sub('next/os-linux/src/input.rs', [
        ('const fn returned() {}', 'fn returned() { crate::handover::delay(); }'),
        ('        grab(self.device.fd())?;\n', d + ' grab(self.device.fd())?; ' + d + '\n'),
        ('        let read = self.witness.read_all(&mut theirs);', d + '\n        let read = self.witness.read_all(&mut theirs);\n' + d),
        ('            ungrab(fd);\n            done.store', d + ' ungrab(fd); ' + d + '\n done.store'),
        back,
    ])
sub('next/os-linux/tests/attack.rs', [('        stuck += sa + sb;', '        if !da.is_empty() || !db.is_empty() { println!("LEFT plain {da:?} out {db:?}"); }\n        stuck += sa + sb;')])
sub('scripts/uinput-tests.sh', [('-e "SEED=${SEED:-}")', '-e "SEED=${SEED:-}" -e "D=${D:-0}" -e "TOGGLES=${TOGGLES:-40}" -e "LOAD=${LOAD:-0}" ${MORE_MOUNT:+-v "$MORE_MOUNT:/more"})')])
P
[ -z "${MORE:-}" ] || python3 "$MORE" "$snap"
export CARGO_TARGET_DIR=$PWD/target/snapt
cd "$snap"
export SHOW=1 THREADS=1
for seed in ${SEEDS:-1 2 3}; do
  echo "START $seed"
  SEED=$seed ROUNDS=${ROUNDS:-6} D=${D:-20000} timeout 170 scripts/uinput-tests.sh attack a_handover |
    grep -E "${SHOWN:-HANDOVER|LEFT|round|panick}" || echo "seed $seed: no result"
done
