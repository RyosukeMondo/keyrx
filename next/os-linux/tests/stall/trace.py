# For why.sh: a copy of keyrx that says what became of every single tap. The worker
# writes its hand-overs to a file in the container, and the test prints them.
#   HUMAN=1  a quick typist instead of keys of 0.5 to 25 ms
import os
import sys
b = sys.argv[1] + '/'
def sub(p, pairs):
    s = open(b + p).read()
    for x, y in pairs:
        assert s.count(x) == 1, (p, x, s.count(x))
        s = s.replace(x, y)
    open(b + p, 'w').write(s)
sub('next/os-linux/src/handover.rs', [('pub fn delay() {', '''pub fn trace(line: &str) {
    use std::io::Write as _;
    if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open("/tmp/kxtrace") {
        let _ = f.write_all(format!("{line}\\n").as_bytes());
    }
}
pub fn delay() {''')])
h = 'next/os-linux/src/input/hands.rs'
sub(h, [
    ('            let (more, seen, released) = self.ungrab(&pressed);',
     '''            let (more, seen, released) = self.ungrab(&pressed);
            let ended = clock::now();
            for code in &pressed { crate::handover::trace(&format!("W {code} {since} {released} {ended}")); }
            for e in missed.iter().chain(&more).chain(&seen) {
                if is_loss(e) { crate::handover::trace(&format!("D {}", clock::stamp(e.timestamp()))); }
            }'''),
    ('use crate::stuck;', 'use crate::stuck;\nuse crate::node::is_loss;'),
    ('        nobodys.sort_by_key(|(at, _)| *at);',
     '''        nobodys.sort_by_key(|(at, _)| *at);
        for (at, code) in &nobodys { crate::handover::trace(&format!("N {code} {at}")); }'''),
])
sub('next/os-linux/src/input.rs', [
    ('        self.witness.read_all(&mut theirs)?;\n        if mine.iter()', '        self.witness.read_all(&mut theirs)?;\n        let looked = clock::now();\n        if mine.iter()'),
    ('        self.grab(&mut mine, &mut theirs)?;\n        let mut down', '        self.grab(&mut mine, &mut theirs)?;\n        crate::handover::trace(&format!("G 0 {looked} {}", clock::now()));\n        let mut down'),
    ('        self.understand(&missed, last);\n        Vec::new()',
     '''        for e in missed.iter().filter(|e| is_loss(e)) { crate::handover::trace(&format!("D {}", clock::stamp(e.timestamp()))); }
        self.understand(&missed, last);
        Vec::new()'''),
    ('            look_at(&events, &[]);',
     '''            for e in events.iter().filter(|e| is_loss(e)) { crate::handover::trace(&format!("D {}", clock::stamp(e.timestamp()))); }
            look_at(&events, &[]);'''),
])
sub(h, [('            (asked, released)\n', '            crate::handover::trace(&format!("U 0 {asked} {released}"));\n            (asked, released)\n')])
t = 'next/os-linux/tests/attack.rs'
sub(t, [
    ('    for round in 0..n("ROUNDS", 3) {\n        let mut k = Pretend::new("hand");',
     '    for round in 0..n("ROUNDS", 3) {\n        std::fs::write("/tmp/kxtrace", "").unwrap();\n        let mut k = Pretend::new("hand");'),
    ('let (mut r, mut c) = (Random(seed), BTreeMap::new());',
     'let (mut r, mut c) = (Random(seed), BTreeMap::new()); let mut log: Vec<(u16, u64, u64)> = Vec::new(); let real = || std::time::UNIX_EPOCH.elapsed().unwrap().as_micros() as u64;'),
    ('                k.down(x); std::thread::sleep(Duration::from_micros(500 + n',
     '                let a = real(); k.down(x); std::thread::sleep(Duration::from_micros(500 + n'),
    ('                k.up(x); std::thread::sleep(Duration::from_micros(500 + r.below(25_000)));\n                *c.',
     '                k.up(x); let z = real(); log.push((keyrx_os_linux::code_of(pretend::key(x)).unwrap(), a, z)); std::thread::sleep(Duration::from_micros(500 + r.below(25_000)));\n                *c.'),
    ('            (c, k)\n', '            (c, k, log)\n'),
    ('let (typed, k) = t.join().unwrap();', 'let (typed, k, log) = t.join().unwrap();'),
    ('        assert_eq!(s.worker(), worker);\n        for (c, t) in &typed {',
     '''        assert_eq!(s.worker(), worker);
        {
            let mono = || { let t = nix::time::clock_gettime(nix::time::ClockId::CLOCK_MONOTONIC).unwrap(); t.tv_sec() as i64 * 1_000_000 + t.tv_nsec() as i64 / 1000 };
            let offset = std::time::UNIX_EPOCH.elapsed().unwrap().as_micros() as i64 - mono();
            println!("OFFSET {round} {offset}");
            for (c, a, z) in &log { println!("TAP {round} {c} {a} {z}"); }
            let us = |t: std::time::SystemTime| t.duration_since(std::time::UNIX_EPOCH).unwrap().as_micros();
            for (t, c, v) in plain.look() { println!("PLAIN {round} {c} {v} {}", us(*t)); }
            for (t, c, v) in out.look() { println!("OUT {round} {c} {v} {}", us(*t)); }
            for l in std::fs::read_to_string("/tmp/kxtrace").unwrap().lines() { println!("KX {round} {l}"); }
        }
        for (c, t) in &typed {'''),
])
# measure.sh shows only some lines: keep all.

if os.environ.get('HUMAN'):
    # A quick typist: down 40 to 120 ms, 30 to 150 ms until the next key, and
    # one key in three is the same again.
    sub(t, [
        ('Duration::from_micros(500 + n("FROM", 0) * 1000 + r.below(25_000))', 'Duration::from_micros(40_000 + r.below(80_000))'),
        ('Duration::from_micros(500 + r.below(25_000))', 'Duration::from_micros(30_000 + r.below(120_000))'),
        ('let x = KEYS[r.below(6) as usize];\n                let a', 'let x = if r.below(3) == 0 { last } else { KEYS[r.below(6) as usize] }; last = x;\n                let a'),
        ('let mut log: Vec<(u16, u64, u64)> = Vec::new();', 'let mut log: Vec<(u16, u64, u64)> = Vec::new(); let mut last = KEYS[0];'),
    ])
