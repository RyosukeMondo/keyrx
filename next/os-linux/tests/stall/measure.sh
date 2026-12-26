#!/usr/bin/env bash
# Makes target/snap, a copy of HEAD with random sleeps around every call of a
# hand-over, and measures keys that stay down, get lost or are typed twice.
# Needs /dev/uinput and docker. D: the longest sleep in microseconds.
set -euo pipefail
cd "$(dirname "$0")/../../../.."
[ ! -e target/snap ] || { echo "remove target/snap first" >&2; exit 2; }
mkdir -p target/snap; git archive ${1:-HEAD} | tar -x -C target/snap
cp next/os-linux/tests/stall/attack.rs target/snap/next/os-linux/tests/attack.rs
python3 - <<'P'
import re
b='target/snap/'
def sub(p,pairs):
    s=open(b+p).read()
    for x,y in pairs:
        assert s.count(x)==1,(x,s.count(x)); s=s.replace(x,y)
    open(b+p,'w').write(s)
sub('next/os-linux/src/handover.rs',[('/// Takes a keyboard. Not','''pub fn delay() {
    static MOST: std::sync::LazyLock<u64> = std::sync::LazyLock::new(|| std::env::var("D").ok().and_then(|v| v.parse().ok()).unwrap_or(0));
    if *MOST > 0 {
        let t = clock::now().wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 33;
        if t % 3 == 0 { std::thread::sleep(std::time::Duration::from_micros(t % *MOST)); }
    }
}

/// Takes a keyboard. Not''')])
d='crate::handover::delay();'
sub('next/os-linux/src/input.rs',[('const fn held_up() {}','fn held_up() { crate::handover::delay(); }'),
 ('const fn at(_moment: Moment) {}','fn at(moment: Moment) { crate::handover::delay(); let _ = moment; }')])
sub('next/os-linux/src/input/hands.rs',[
 ('        let read = self.witness.read_all(theirs);',d+'\n        let read = self.witness.read_all(theirs);\n'+d),
 ('            ungrab(fd);\n            let _ = stuck::release',d+' ungrab(fd); '+d+'\n let _ = stuck::release'),
 ('            done.store',d+' done.store'),
 ('            let Ok(held) = self.device',d+' let Ok(held) = self.device'),
 ('            theirs.clear();',d+' theirs.clear();'),
 ('        self.mute = stuck::press(self.device.fd(), codes).is_err();',d+' self.mute = stuck::press(self.device.fd(), codes).is_err(); '+d),
 ('        self.device.settle();\n        let _ = self.witness.read_all',d+' self.device.settle(); '+d+'\n let _ = self.witness.read_all'),
])
sub('next/os-linux/tests/attack.rs',[('        stuck += sa + sb;','        if !da.is_empty() { println!("LEFT {da:?}"); }\n        stuck += sa + sb;')])
sub('scripts/uinput-tests.sh',[('-e "SEED=${SEED:-}")','-e "SEED=${SEED:-}" -e "D=${D:-0}" -e "TOGGLES=${TOGGLES:-40}")')])
P

cd target/snap
export CARGO_TARGET_DIR=$PWD/../snapt SHOW=1 THREADS=1
for seed in 1 2 3; do
  SEED=$seed ROUNDS=${ROUNDS:-6} D=${D:-20000} timeout 170 scripts/uinput-tests.sh attack a_handover | grep -E "HANDOVER|LEFT|round|panick"
done
