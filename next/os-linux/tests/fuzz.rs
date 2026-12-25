//! Random typing while everything goes wrong at once: orders, crashes, frozen
//! processes, a keyboard that is pulled out. Afterwards no key is down, neither
//! for the programs that read the output nor for those that read the keyboard.
//!
//! `ROUNDS=30 SEED=7 scripts/uinput-tests.sh fuzz`
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

mod pretend;

use std::collections::BTreeSet;
use std::process::{Child, Stdio};
use std::time::{Duration, Instant};

use nix::sys::signal::Signal;
use nix::unistd::Pid;
use pretend::service::{rules, Service, KEYRX};
use pretend::typing::Random;
use pretend::{pause, wait_until, Eyes, Pretend};

/// While the service rests, these reach the computer the test runs on, so they
/// are keys that do nothing there.
const KEYS: [&str; 9] = [
    "F13", "F14", "F15", "F16", "F17", "LShift", "LCtrl", "RCtrl", "Escape",
];

const HOLDS: &str = r#"F13 = { tap = "Space", hold_layer = "nav", after = 60 }
F14 = { tap = "F", hold = "LShift", after = 50 }
F15 = { once = "LShift", within = 200 }
F16 = "LCtrl+C"
[[keyboard.when]]
layer = "nav"
[keyboard.when.keys]
F17 = "Left"
LShift = { type = ["X", "Y"] }"#;
const HOSTILE: &str = "Escape = \"A\"\nLCtrl = \"F\"\nRCtrl = \"F\"\nF13 = \"Space\"";

fn number(name: &str, otherwise: u64) -> u64 {
    let text = std::env::var(name).unwrap_or_default();
    text.parse().unwrap_or(otherwise)
}

/// Follows what a program sees of the keys.
struct Down {
    eyes: Eyes,
    keys: BTreeSet<String>,
    seen: usize,
}

impl Down {
    fn of(eyes: Eyes) -> Self {
        let (keys, seen) = (BTreeSet::new(), 0);
        Self { eyes, keys, seen }
    }

    fn look(&mut self) {
        let typed = self.eyes.typed();
        for word in typed.split_whitespace() {
            self.seen += 1;
            let (press, key) = word.split_at(1);
            match press {
                "+" => drop(self.keys.insert(key.to_owned())),
                _ => drop(self.keys.remove(key)),
            }
        }
    }
}

/// One of the things that can happen. Commands run beside the typing.
fn happen(random: &mut Random, service: &Service, running: &mut Vec<Child>) -> &'static str {
    let mut ask = |words: &[&str]| {
        let mut command = service.command(words);
        command.stdout(Stdio::null()).stderr(Stdio::null());
        running.push(command.spawn().unwrap());
    };
    match random.below(12) {
        0 => ask(&["pause"]),
        1 | 2 => ask(&["resume"]),
        3 => ask(&["profiles", "use", "holds"]),
        4 => ask(&["profiles", "use", "hostile"]),
        5 => ask(&["profiles", "keep"]),
        6 => ask(&["profiles", "back"]),
        7 => ask(&["record", "on"]),
        8 => ask(&["record", "off"]),
        9 => {
            // It may be between two workers, and too many crashes are a crash
            // less to look for.
            service.signal(service.worker(), Signal::SIGKILL);
            return "kill the worker";
        }
        10 => {
            service.signal(service.worker(), Signal::SIGSTOP);
            return "stop the worker";
        }
        _ => {
            if let Some(mut client) = running.pop() {
                let _ = client.kill();
                let _ = client.wait();
            }
            return "kill a client";
        }
    }
    "a command"
}

/// Another worker has another output.
fn follow(service: &Service, worker: &mut Pid, outputs: &mut Vec<Down>) {
    let now = service.worker();
    if now == *worker {
        return;
    }
    *worker = now;
    wait_until("the next output", || {
        service.ask(&["status"]).status.success()
    });
    outputs.push(Down::of(service.output()));
}

/// It has the keyboard, or was told to pause meanwhile.
fn wait_for_keyboard(service: &Service, story: &str) {
    let start = Instant::now();
    loop {
        let status = service.ask(&["status"]).stdout;
        let status = String::from_utf8(status).unwrap();
        if status.contains("\"keyboards_held\":1") || status.contains("\"paused\"") {
            return;
        }
        let late = start.elapsed() > Duration::from_secs(5);
        assert!(!late, "no keyboard and no pause: {status}\n{story}");
        pause(5);
    }
}

fn round(seed: u64) -> (usize, usize, usize) {
    let mut random = Random(seed);
    let mut k = Pretend::new("fuzz");
    let options = ["--trial-ms", "400", "--freeze-ms", "300", "--good-ms", "1"];
    let first = [HOLDS, HOSTILE][usize::from(seed.is_multiple_of(2))];
    let mut service = Service::with(KEYRX.as_ref(), &k, &rules(first), &options);
    service.profile("holds", &rules(HOLDS));
    service.profile("hostile", &rules(HOSTILE));
    let mut plain = Down::of(Eyes::on(&k.name, false));
    let mut outputs = vec![Down::of(service.output())];
    let mut worker = service.worker();
    let (mut held, mut running) = (BTreeSet::<&str>::new(), Vec::new());
    let mut story = Vec::new();
    for step in 1..=300 {
        if step % 30 == 0 {
            // Else it would rest most of the time: it takes a keyboard only
            // when no key is down, and the emergency keys last.
            held.iter().for_each(|key| k.up(key));
            held.clear();
            wait_until("an answer", || service.ask(&["resume"]).status.success());
            wait_for_keyboard(&service, &format!("seed {seed}, step {step}: {story:?}"));
            follow(&service, &mut worker, &mut outputs);
        }
        // The emergency chord is there, but not all the time.
        let keys: &[&str] = if random.below(12) > 0 {
            &KEYS[..7]
        } else {
            &KEYS[7..]
        };
        let key: &str = random.pick(keys).unwrap();
        let press = held.insert(key);
        if !press {
            held.remove(key);
        }
        k.key(key, press);
        if random.below(12) == 0 {
            story.push(happen(&mut random, &service, &mut running));
        }
        // Mostly fast, sometimes long enough for a hold.
        pause([1, 5, 20, 90][usize::try_from(random.below(4)).unwrap()]);
        follow(&service, &mut worker, &mut outputs);
        outputs.iter_mut().for_each(Down::look);
        plain.look();
    }
    held.iter().for_each(|key| k.up(key));
    // Longer than every limit: tap-hold, once, trial, freeze.
    pause(1_500);
    for mut client in running {
        let _ = client.kill();
        let _ = client.wait();
    }
    follow(&service, &mut worker, &mut outputs);
    outputs.iter_mut().for_each(Down::look);
    plain.look();
    let story = story.join(", ");
    assert_eq!(plain.keys, BTreeSet::new(), "seed {seed}: {story}");
    let live = outputs.last_mut().unwrap();
    assert_eq!(live.keys, BTreeSet::new(), "seed {seed}: {story}");

    // And it still does what it should.
    wait_until("an answer", || service.ask(&["resume"]).status.success());
    service.wait_until_held();
    live.eyes.typed();
    k.tap("F20");
    live.eyes.expect("+F20 -F20");
    service.stop();
    let remapped = outputs.iter().map(|o| o.seen).sum();
    (outputs.len() - 1, remapped, plain.seen)
}

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn no_key_stays_down_whatever_happens() {
    let (rounds, seed) = (number("ROUNDS", 6), number("SEED", 1));
    for seed in seed..seed + rounds {
        let (crashes, remapped, plain) = round(seed);
        println!(
            "seed {seed}: no key down; {crashes} crashes, {remapped} key events of the \
             service, {plain} of the plain keyboard"
        );
    }
}
