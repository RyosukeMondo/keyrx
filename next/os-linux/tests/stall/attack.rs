#![allow(warnings, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
mod pretend;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::sync::{Arc, atomic::{AtomicBool, AtomicU32, Ordering}};
use std::time::{Duration, Instant};
use std::collections::BTreeMap;
use keyrx_migrate::random::Random;
use nix::sys::signal::Signal;
use pretend::service::{faulty, rules, until_plain, Service, KEYRX};
use pretend::{pause, wait_until, word, Eyes, Pretend, Seen};

fn n(name: &str, or: u64) -> u64 { std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(or) }
struct Load(Vec<std::process::Child>);
impl Load { fn new() -> Self { Self((0..n("LOAD", 0)).map(|_| std::process::Command::new("sh").args(["-c","while :; do :; done"]).spawn().unwrap()).collect()) } }
impl Drop for Load { fn drop(&mut self) { for c in &mut self.0 { let _ = c.kill(); let _ = c.wait(); } } }
const KEYS: [&str; 6] = ["F14","F15","F16","F17","F18","F19"];
fn chord(k: &mut Pretend) { for x in ["LCtrl","RCtrl","Escape"] { k.down(x) } for x in ["Escape","RCtrl","LCtrl"] { k.up(x) } }

/// presses, presses again without release (= was stuck), down at the end
fn judge(seen: &[Seen]) -> (BTreeMap<u16,u64>, u64, Vec<u16>) {
    let (mut p, mut stuck, mut down) = (BTreeMap::new(), 0, Vec::new());
    for &(_, c, v) in seen { match v {
        1 => { *p.entry(c).or_insert(0) += 1; if down.contains(&c) { stuck += 1 } else { down.push(c) } }
        0 => down.retain(|d| *d != c), _ => {} } }
    (p, stuck, down)
}

#[test] #[ignore]
fn a_handover() {
    let mut r = Random(n("SEED", 1));
    let _load = Load::new();
    let (mut taps, mut lost, mut twice, mut stuck, mut end) = (0u64, 0u64, 0u64, 0u64, 0);
    for round in 0..n("ROUNDS", 3) {
        let mut k = Pretend::new("hand");
        let mut plain = Eyes::on(&k.name, false);
        let s = Service::start(&k, &rules("F13 = \"F20\""));
        let mut out = s.output();
        let worker = s.worker();
        out.typed(); plain.typed();
        let go = Arc::new(AtomicBool::new(true));
        let on = Arc::clone(&go);
        let seed = r.below(1 << 30);
        let t = std::thread::spawn(move || {
            let (mut r, mut c) = (Random(seed), BTreeMap::new());
            while on.load(Ordering::Relaxed) {
                let x = KEYS[r.below(6) as usize];
                k.down(x); std::thread::sleep(Duration::from_micros(500 + n("FROM", 0) * 1000 + r.below(25_000)));
                k.up(x); std::thread::sleep(Duration::from_micros(500 + r.below(25_000)));
                *c.entry(keyrx_os_linux::code_of(pretend::key(x)).unwrap()).or_insert(0u64) += 1;
            }
            (c, k)
        });
        for _ in 0..n("TOGGLES", 40) {
            let stop = n("STOP", 0) > 0;
            s.ok(&["pause"]);
            let mut c = s.command(&["resume"]).stdout(std::process::Stdio::null()).spawn().unwrap();
            if stop { for _ in 0..4 { std::thread::sleep(Duration::from_micros(r.below(8_000)));
                s.signal(worker, Signal::SIGSTOP); pause(5 + r.below(50)); s.signal(worker, Signal::SIGCONT); } }
            c.wait().unwrap(); pause(r.below(40));
        }
        go.store(false, Ordering::Relaxed);
        let (typed, k) = t.join().unwrap();
        pause(500);
        let (a, sa, da) = judge(plain.look()); let (b, sb, db) = judge(out.look());
        assert_eq!(s.worker(), worker);
        for (c, t) in &typed { let got = a.get(c).unwrap_or(&0) + b.get(c).unwrap_or(&0);
            taps += t; lost += t.saturating_sub(got); twice += got.saturating_sub(*t); }
        stuck += sa + sb; end += da.len() + db.len();
        if sa + sb > 0 || !da.is_empty() || !db.is_empty() { println!("round {round}: plain stuck {sa} {da:?} out stuck {sb} {db:?}"); }
    }
    println!("HANDOVER taps {taps} lost {lost} twice {twice} stuck-until-next-press {stuck} down at end {end}");
}

#[test] #[ignore]
fn b_escape_chaos() {
    let mut r = Random(n("SEED", 1));
    let _load = Load::new();
    let mut k = Pretend::new("chaos");
    let s = Service::with(KEYRX.as_ref(), &k, &rules("Escape = \"F20\""), &["--freeze-ms", "30000"]);
    let (mut bad, mut restarts, rounds) = (0, 0, n("ROUNDS", 4));
    for round in 0..rounds {
        let w = s.worker();
        k.down("Escape");
        let t = Instant::now();
        while t.elapsed() < Duration::from_millis(5_030) {
            let zz = nix::sys::signal::kill(w, Signal::SIGSTOP); if zz.is_err() { println!("GONE at {:?}: {}", t.elapsed(), s.said()); }
            pause(200 + r.below(700));
            if t.elapsed() >= Duration::from_millis(5_030) { break }
            if nix::sys::signal::kill(w, Signal::SIGCONT).is_err() { println!("GONE at {:?}: {}", t.elapsed(), s.said()); } pause(30 + r.below(60));
        }
        k.up("Escape"); k.tap("F14"); let _ = nix::sys::signal::kill(w, Signal::SIGCONT);
        pause(400);
        if s.worker() != w { restarts += 1 }
        wait_until("status", || s.ask(&["status"]).status.success());
        let m = s.mode();
        if m != "emergency" { bad += 1; println!("round {round}: {m}"); }
        s.ok(&["resume"]); s.wait_until_held();
    }
    println!("ESCAPE-CHAOS {bad} bad of {rounds}, restarts {restarts}");
}

#[test] #[ignore]
fn c_restart_in_hold() {
    let mut r = Random(n("SEED", 1));
    let _load = Load::new();
    let mut k = Pretend::new("restart");
    let mut plain = Eyes::on(&k.name, false);
    for round in 0..n("ROUNDS", 4) {
        let s = Service::start(&k, &rules("F13 = \"F20\"\nEscape = \"F21\""));
        let mut out = s.output();
        let at = 300 + r.below(4_500);
        k.down("Escape"); pause(at);
        plain.typed();
        let w = s.worker();
        let how = [Signal::SIGKILL, Signal::SIGSTOP][round as usize % 2];
        let since = s.signal(w, how);
        // F14 is typed until others see it; F14 does not touch Escape
        let plain_after = loop { k.tap("F14"); if plain.look().iter().any(|x| x.2 == 1) { break since.elapsed() }
            assert!(since.elapsed() < Duration::from_secs(6)); std::thread::sleep(Duration::from_micros(300)); };
        pause(2_500);
        let held_during = s.held(); let mode_during = s.mode();
        k.up("Escape");
        let back = s.wait_until_held();
        plain.typed(); pause(30);
        k.tap("F14"); chord(&mut k);
        wait_until("emergency", || s.mode() == "emergency");
        plain.typed(); k.tap("F14"); plain.expect("+F14 -F14");
        println!("RESTART round {round}: {how:?} after {at} ms of Escape: plain after {plain_after:?}; while still down held={held_during} {mode_during}; rules {back:?} after release; chord works after");
    }
}

#[test] #[ignore]
fn d_chord_while_it_hangs() {
    let mut k = Pretend::new("hang");
    let mut plain = Eyes::on(&k.name, false);
    let s = Service::with(&faulty(), &k, &rules("F13 = \"F24\""), &[]);
    let w = s.worker();
    k.tap("F13"); pause(500);
    let t = Instant::now();
    chord(&mut k);
    pause(200); chord(&mut k);
    let mut plain_at = None;
    while t.elapsed() < Duration::from_secs(6) { plain.typed(); k.tap("F14"); pause(3);
        let p = !plain.look().is_empty();
        if plain_at.is_none() && p { plain_at = Some(t.elapsed()); println!("plain at {:?}", t.elapsed()); }
        if plain_at.is_some() && !p { println!("remapped again at {:?}", t.elapsed()); break } }
    println!("CHORD-IN-HANG mode afterwards {}, worker changed {}", s.mode(), s.worker() != w);
}

#[test] #[ignore]
fn e_kill_after_emergency() {
    let mut r = Random(n("SEED", 1));
    let rounds = n("ROUNDS", 10);
    for within in [0u64, 5_000, 10_000, 20_000, 40_000, 80_000] { let mut lost = 0;
    for _ in 0..rounds {
        let mut k = Pretend::new("after");
        let mut plain = Eyes::on(&k.name, false);
        let s = Service::start(&k, &rules("F13 = \"F20\""));
        let w = s.worker();
        chord(&mut k);
        let since = Instant::now();
        // as soon as the user sees the plain keyboard
        until_plain(&mut k, &mut plain, since);
        std::thread::sleep(Duration::from_micros(within));
        s.signal(w, Signal::SIGKILL);
        pause(900);
        wait_until("status", || s.ask(&["status"]).status.success());
        if s.mode() != "emergency" { lost += 1 }
    }
    println!("KILL-AFTER-EMERGENCY {within} us after the first plain key: forgotten {lost} of {rounds}"); }
}

fn conn(s: &Service) -> std::io::Result<UnixStream> { UnixStream::connect(s.folder.path().join("run/control.sock")) }

#[test] #[ignore]
fn j_starved_after_the_chord() {
    for round in 0..n("ROUNDS", 5) {
    let mut k = Pretend::new("starve");
    let mut plain = Eyes::on(&k.name, false);
    let s = Service::start(&k, &rules("F13 = \"F20\""));
    let w = s.worker();
    chord(&mut k); let t = Instant::now();
    until_plain(&mut k, &mut plain, t);
    let first = t.elapsed();
    s.signal(w, Signal::SIGSTOP); // it does not get to run any more
    pause(3_200);
    wait_until("status", || s.ask(&["status"]).status.success());
    println!("STARVED round {round}: chord, plain after {first:?}, then no CPU: mode {} held {}", s.mode(), s.held());
    }
}

#[test] #[ignore]
fn f_nine() {
    let k = Pretend::new("nine");
    let s = Arc::new(Service::start(&k, &rules("F13 = \"F20\"")));
    let mut keep = Vec::new();
    for _ in 0..8 { let mut c = conn(&s).unwrap(); c.write_all(b"{\"v\":1,\"id\":1,\"ask\":\"status\"}\n").unwrap();
        let mut l = String::new(); BufReader::new(c.try_clone().unwrap()).read_line(&mut l).unwrap(); keep.push(c); }
    for hammers in [0u64, 1, 10, 100, 200] {
        let on = Arc::new(AtomicBool::new(true));
        let ts: Vec<_> = (0..hammers).map(|_| { let (s, on) = (Arc::clone(&s), Arc::clone(&on));
            std::thread::spawn(move || while on.load(Ordering::Relaxed) { if let Ok(mut c) = conn(&s) {
                let _ = c.set_read_timeout(Some(Duration::from_secs(20)));
                let _ = c.write_all(b"{\"v\":1,\"id\":1,\"ask\":\"status\"}\n"); let mut b = [0u8; 4096];
                while std::io::Read::read(&mut c, &mut b).is_ok_and(|n| n > 0) {} } }) }).collect();
        pause(1_000);
        for what in ["pause", "resume", "pause"] {
            let t = Instant::now(); let o = s.command(&[what]).output().unwrap();
            println!("NINE hammers {hammers}: {what} {} after {:?} {}", o.status, t.elapsed(), String::from_utf8_lossy(&o.stdout).trim().chars().take(130).collect::<String>());
        }
        on.store(false, Ordering::Relaxed);
        for t in ts { let _ = t.join(); }
        println!("NINE after: {:?}", s.command(&["resume"]).output().unwrap().status);
    }
}

#[test] #[ignore]
fn h_same_batch() {
    let mut k = Pretend::new("batch");
    let mut plain = Eyes::on(&k.name, false);
    let s = Service::start(&k, &rules("F13 = \"F20\""));
    let mut out = s.output(); let w = s.worker();
    s.signal(w, Signal::SIGSTOP); pause(50); out.typed(); plain.typed();
    chord(&mut k); for x in KEYS { k.tap(x) }
    s.signal(w, Signal::SIGCONT); pause(500);
    println!("BATCH mode {} plain [{}] out [{}]", s.mode(), plain.typed(), out.typed());
}

#[test] #[ignore]
fn i_name() {
    let mut k = Pretend::new("who");
    let s = Service::start(&k, &rules("F13 = \"F20\""));
    let _r = s.record(&mut k);
    println!("WHO {}", s.ok(&["status"]));
}

fn ready(s: &Service) { for _ in 0..5 { if s.ask(&["status"]).status.success() { return } pause(200) } wait_until("status", || s.ask(&["status"]).status.success()); }

#[test] #[ignore]
fn k_hang_race() {
    let (from, step) = (n("FROM", 1690), n("STEP", 5));
    let mut tally: BTreeMap<String, u64> = BTreeMap::new();
    for i in 0..n("ROUNDS", 20) {
        let ms = from + i * step;
        unsafe { std::env::set_var("HANG_MS", ms.to_string()) };
        let mut k = Pretend::new("race");
        let mut plain = Eyes::on(&k.name, false);
        let s = Service::with(&faulty(), &k, &rules("F13 = \"F24\""), &[]);
        let w = s.worker();
        k.tap("F13"); pause(300); chord(&mut k);
        pause(2_600);
        ready(&s);
        let (m, same) = (s.mode(), s.worker() == w);
        plain.typed(); k.tap("F14"); pause(30);
        let is_plain = plain.typed() == "+F14 -F14";
        let t = format!("{m} plain={is_plain} same_worker={same}");
        if m != "emergency" { println!("HANG {ms} ms: {t}\n{}", s.said()); }
        *tally.entry(t).or_insert(0) += 1;
    }
    println!("HANGRACE {from}+{step}: {tally:?}");
}

#[test] #[ignore]
fn l_repeat_in_hang() {
    for hz in [30u64, 60] {
        let mut k = Pretend::new("repeat");
        let s = Service::with(&faulty(), &k, &rules("F13 = \"F24\""), &[]);
        let w = s.worker();
        k.tap("F13"); pause(100);
        k.down("F15"); let t = Instant::now(); pause(250);
        while t.elapsed() < Duration::from_millis(1_900) { if hz > 0 { k.raw(keyrx_os_linux::code_of(pretend::key("F15")).unwrap(), 2); pause(1000 / hz) } else { pause(20) } }
        k.up("F15"); pause(1_200); ready(&s);
        println!("REPEAT {hz} Hz of one held key in a hang: {} new worker {}", s.mode(), s.worker() != w);
    }
}

#[test] #[ignore]
fn m_chord_on_two_in_hang() {
    let mut k = Pretend::new("one"); let mut two = Pretend::new("two");
    let s = Service::new(&faulty(), &k, &["--device", &two.name]);
    s.profile("p", &rules("F13 = \"F24\"")); s.use_and_keep("p"); wait_until("both", || s.held() == 2);
    k.tap("F13"); pause(300);
    k.down("LCtrl"); two.down("RCtrl"); two.down("Escape"); two.up("Escape"); two.up("RCtrl"); k.up("LCtrl");
    pause(2_600); ready(&s);
    println!("TWO chord across keyboards in a hang: {}", s.mode());
}

fn once(k: &mut Pretend, out: &mut Eyes, times: &mut Vec<Duration>) {
    out.typed(); let t = Instant::now(); k.down("F13");
    while !out.look().iter().any(|x| x.2 == 1) { std::thread::yield_now(); assert!(t.elapsed() < Duration::from_secs(3)); }
    times.push(t.elapsed()); k.up("F13"); pause(4);
}
#[test] #[ignore]
fn o_flood() {
    let mut k = Pretend::new("flood");
    let text = "version = 1\n[[keyboard]]\nmatch = \"*\"\n[keyboard.keys]\nF13 = \"F20\"\n[[keyboard.when]]\napp = \"Game\"\n[keyboard.when.keys]\nF13 = \"F21\"\n";
    let s = Arc::new(Service::start(&k, text));
    let mut out = s.output();
    for (what, long) in [("quiet", 0usize), ("flood", 1), ("flood, 50 kB of names", 6_000)] {
        let on = Arc::new(AtomicBool::new(true)); let count = Arc::new(AtomicU32::new(0));
        let h = { let (s, on, count) = (Arc::clone(&s), Arc::clone(&on), Arc::clone(&count)); std::thread::spawn(move || { if long == 0 { return }
            let mut c = conn(&s).unwrap(); let mut r = BufReader::new(c.try_clone().unwrap());
            let mut odd = false; while on.load(Ordering::Relaxed) { odd = !odd;
                let names = std::iter::repeat(if odd { "\"Game\"" } else { "\"Other\"" }).take(long).collect::<Vec<_>>().join(",");
                c.write_all(format!("{{\"v\":1,\"id\":1,\"ask\":\"set_app\",\"names\":[{names}]}}\n").as_bytes()).unwrap();
                let mut l = String::new(); if r.read_line(&mut l).unwrap_or(0) == 0 { println!("cut off"); return }
                if count.fetch_add(1, Ordering::Relaxed) == 0 { println!("first answer {}", l.trim()); } } }) };
        pause(200); let mut ts = Vec::new(); for _ in 0..400 { once(&mut k, &mut out, &mut ts) }
        on.store(false, Ordering::Relaxed); h.join().unwrap(); ts.sort();
        println!("FLOOD {what}: key median {:?} p99 {:?} worst {:?}; {} set_app", ts[200], ts[396], ts[399], count.load(Ordering::Relaxed));
        pause(300);
    }
}

#[test] #[ignore]
fn p_false_source() {
    let mut k = Pretend::new("source");
    let text = "version = 1\n[[keyboard]]\nmatch = \"*\"\n[keyboard.keys]\nF13 = \"F20\"\n[[keyboard.when]]\napp = \"Game\"\n[keyboard.when.keys]\nF13 = \"F21\"\n";
    let s = Service::start(&k, text); let mut out = s.output();
    let line = |names: &str| format!("{{\"v\":1,\"id\":1,\"ask\":\"set_app\",\"names\":[{names}]}}\n");
    let ask = |c: &mut UnixStream, l: String| { c.write_all(l.as_bytes()).unwrap(); let mut a = String::new(); BufReader::new(c.try_clone().unwrap()).read_line(&mut a).unwrap(); a };
    let mut bad = conn(&s).unwrap(); let mut good = conn(&s).unwrap();
    println!("SOURCE false one first: {}", ask(&mut bad, line("\"Game\"")).trim());
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(25) { ask(&mut bad, line("\"Game\"")); let r = ask(&mut good, line("\"Other\"")); if t.elapsed().as_secs() % 12 == 0 { println!("SOURCE real one at {:?}: {}", t.elapsed(), r.trim()); } pause(3_000); }
    out.typed(); k.tap("F13"); pause(30); println!("SOURCE typed {} ; status {}", out.typed(), s.ok(&["status"]));
    let t = Instant::now(); loop { let r = ask(&mut good, line("\"Other\"")); if !r.contains("busy") { break } pause(100) } println!("SOURCE silent false one lost it after {:?}", t.elapsed());
}

#[test] #[ignore]
fn s_busy_worker() {
    for ms in [2000u64, 500, 200] {
        let _load = Load::new();
        let mut k = Pretend::new("busy");
        let s = Service::with(KEYRX.as_ref(), &k, &rules("F13 = \"F20\""), &["--freeze-ms", &ms.to_string(), "--good-ms", "100"]);
        let t = Instant::now(); let mut toggles = 0;
        while t.elapsed() < Duration::from_secs(n("SECS", 25)) { for _ in 0..20 { k.tap("F13"); pause(3) } let _ = s.ask(&["pause"]); let _ = s.ask(&["resume"]); toggles += 1; }
        let said = s.said();
        println!("BUSY limit {ms} ms: {toggles} toggles, ended itself {}, by the watchdog {}", said.matches("hangs").count(), said.matches("was frozen").count());
    }
}

#[test] #[ignore]
fn u_emergency_typing() {
    let mut r = Random(n("SEED", 1)); let _load = Load::new();
    let (mut lost, mut twice, mut stuck, mut taps) = (0u64, 0u64, 0u64, 0u64); let rounds = n("ROUNDS", 30);
    let mut k = Pretend::new("etyping"); let mut plain = Eyes::on(&k.name, false);
    let s = Service::start(&k, &rules("F13 = \"F20\"")); let mut out = s.output(); let w = s.worker();
    for _ in 0..rounds {
        plain.typed(); out.typed(); let mut c: BTreeMap<u16, u64> = BTreeMap::new();
        let stop = r.below(2) == 0; if stop { s.signal(w, Signal::SIGSTOP); }
        // fewer than the kernel keeps
        for part in 0..2 { for _ in 0..3 { let x = KEYS[r.below(6) as usize]; k.down(x); std::thread::sleep(Duration::from_micros(r.below(3000))); k.up(x); std::thread::sleep(Duration::from_micros(r.below(3000)));
            *c.entry(keyrx_os_linux::code_of(pretend::key(x)).unwrap()).or_insert(0) += 1; taps += 1 } if part == 0 { chord(&mut k) } }
        if stop { s.signal(w, Signal::SIGCONT); }
        wait_until("emergency", || s.mode() == "emergency"); pause(60);
        let (a, sa, da) = judge(plain.look()); let (b, sb, db) = judge(out.look());
        for (c, t) in &c { let got = a.get(c).unwrap_or(&0) + b.get(c).unwrap_or(&0); lost += t.saturating_sub(got); twice += got.saturating_sub(*t); }
        stuck += sa + sb + (da.len() + db.len()) as u64;
        s.ok(&["resume"]); s.wait_until_held();
    }
    println!("EMERGENCY-TYPING rounds {rounds} taps {taps} lost {lost} twice {twice} stuck {stuck}");
}
