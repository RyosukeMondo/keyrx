//! The same settings file and the same typing give the same keys on macOS, on
//! Windows and on Linux.
//!
//! Windows and macOS are their whole backends on a pretend computer. Linux is
//! the service on `keyrx_host::fake`: its backend hands named keys on as they
//! are, and `next/os-linux/tests` compares that with real input devices.
//!
//! What is left out, since the systems differ on purpose: repeats (Linux makes
//! them in the kernel), the Ctrl that Windows makes up for `AltGr`, and what it
//! does around Win+L.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

mod common;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use common::{setup, PC};
use keyrx_engine::{Key, Micros};
use keyrx_host::beat::Unwatched;
use keyrx_host::fake::Computer;
use keyrx_host::load::{Loaded, Loader, ProfileFiles};
use keyrx_host::orders::Desk;
use keyrx_host::{Os, Service};
use keyrx_os_macos::fake::Mac;
use keyrx_os_macos::keys::Place;
use keyrx_os_macos::os::MacOs;
use keyrx_os_windows as win;

const KEYS: [&str; 34] = [
    "A",
    "S",
    "D",
    "F",
    "J",
    "K",
    "H",
    "Q",
    "Semicolon",
    "Space",
    "Enter",
    "Tab",
    "Escape",
    "CapsLock",
    "LShift",
    "RShift",
    "LCtrl",
    "RCtrl",
    "LAlt",
    "LMeta",
    "RMeta",
    "Hangeul",
    "Hanja",
    "Henkan",
    "Muhenkan",
    "KatakanaHiragana",
    "Yen",
    "Ro",
    "Num1",
    "F1",
    "Left",
    "Numpad5",
    "PrintScreen",
    "Backspace",
];

/// Waits this long, then presses or releases.
type Step = (Micros, &'static str, bool);

/// Keys that can be told apart on every system are typed the way people do:
/// some at once, some after each other, some held.
fn typing(seed: u64, count: usize) -> Vec<Step> {
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut next = move |below: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % below
    };
    let mut down: Vec<&'static str> = Vec::new();
    let mut steps = Vec::new();
    for _ in 0..count {
        let wait = [3_000, 40_000, 90_000, 260_000][next(4) as usize] + next(30_000);
        let release = !down.is_empty() && (down.len() > 3 || next(2) == 0);
        if release {
            let key = down.remove(next(down.len() as u64) as usize);
            steps.push((wait, key, false));
        } else {
            let key = KEYS[next(KEYS.len() as u64) as usize];
            if !down.contains(&key) {
                down.push(key);
                steps.push((wait, key, true));
            }
        }
    }
    steps.extend(down.into_iter().map(|key| (30_000, key, false)));
    // The emergency keys end the rules; another test is for that.
    without_emergency(steps)
}

fn without_emergency(steps: Vec<Step>) -> Vec<Step> {
    let is_free = |step: &Step| step.1 != "RCtrl";
    steps.into_iter().filter(is_free).collect()
}

/// One computer with the service.
trait Bench {
    fn pass(&mut self, time: Micros);
    fn key(&mut self, key: Key, down: bool);
    fn typed(&mut self) -> Vec<(Key, bool)>;
}

struct On<O: Os, C> {
    computer: C,
    service: Service<O, Unwatched>,
    _desk: Desk,
}

impl<O: Os, C> On<O, C> {
    fn new(computer: C, os: O, loaded: Loaded) -> Self {
        let (desk, orders) = Desk::new(os.waker());
        let service = Service::new(os, Unwatched, orders, setup(loaded)).unwrap();
        let mut on = Self {
            computer,
            service,
            _desk: desk,
        };
        on.turn();
        on
    }

    fn turn(&mut self) {
        for _ in 0..4 {
            assert_eq!(self.service.turn().unwrap(), None);
        }
    }
}

impl Bench for On<MacOs<Mac>, Mac> {
    fn pass(&mut self, time: Micros) {
        self.computer.pass(time);
        self.turn();
    }
    fn key(&mut self, key: Key, down: bool) {
        let place = Place::of_key(key).unwrap();
        self.computer.key(PC, place, down);
        self.turn();
    }
    fn typed(&mut self) -> Vec<(Key, bool)> {
        // Programs see F13 for PrintScreen; that is its name on macOS.
        let typed = self.computer.typed().into_iter().filter(|t| !t.again);
        let key = |place: Place| match place.0 {
            0x69 => Key::from_name("PrintScreen").unwrap(),
            _ => place.key().unwrap(),
        };
        typed.map(|t| (key(t.place), t.down)).collect()
    }
}

impl Bench for On<win::os::Windows<win::fake::Pc>, win::fake::Pc> {
    fn pass(&mut self, time: Micros) {
        self.computer.pass(time);
        self.turn();
    }
    fn key(&mut self, key: Key, down: bool) {
        let place = win::keys::Place::of_key(key).unwrap();
        self.computer.key(place, down);
        self.turn();
    }
    fn typed(&mut self) -> Vec<(Key, bool)> {
        let typed = self.computer.typed().into_iter();
        typed.map(|(p, down)| (p.key().unwrap(), down)).collect()
    }
}

impl Bench for On<Computer, (Computer, keyrx_host::os::KeyboardId)> {
    fn pass(&mut self, time: Micros) {
        self.computer.0.pass(time);
        self.turn();
    }
    fn key(&mut self, key: Key, down: bool) {
        self.computer.0.key(self.computer.1, key, down);
        self.turn();
    }
    fn typed(&mut self) -> Vec<(Key, bool)> {
        self.computer.0.typed_keys()
    }
}

fn mac(loaded: Loaded) -> impl Bench {
    let mac = Mac::default();
    mac.pass(10_000_000);
    mac.plug(PC, "USB Keyboard", true);
    let board = Box::leak(Box::default());
    let os = MacOs::new(mac.clone(), Arc::clone(&mac.front), board);
    On::new(mac, os, loaded)
}

fn windows(loaded: Loaded) -> impl Bench {
    let pc = win::fake::Pc::default();
    pc.pass(10_000_000);
    let board = Box::leak(Box::default());
    let seen = win::drivers::Seen::default();
    let os = win::os::Windows::new(pc.clone(), Arc::clone(&pc.front), board, seen);
    On::new(pc, os, loaded)
}

fn linux(loaded: Loaded) -> impl Bench {
    let computer = Computer::stepped();
    let keyboard = computer.plug(&["USB Keyboard"]);
    On::new((computer.clone(), keyboard), computer, loaded)
}

/// What arrives, with the time since the start in steps of 1 ms.
fn run(mut bench: impl Bench, steps: &[Step]) -> Vec<(u64, String)> {
    let mut got = Vec::new();
    let mut look = |bench: &mut dyn Bench, now: u64| {
        let word = |(key, down): (Key, bool)| {
            let sign = if down { '+' } else { '-' };
            (now / 1_000, format!("{sign}{}", key.name().unwrap()))
        };
        got.extend(bench.typed().into_iter().map(word));
    };
    let mut now = 0;
    let end = (1_000_000, "A", false);
    for &(wait, name, down) in steps.iter().chain([&end]) {
        let due = now + wait / 1_000 * 1_000;
        while now < due {
            now += 1_000;
            bench.pass(1_000);
            look(&mut bench, now);
        }
        if (wait, name, down) != end {
            bench.key(Key::from_name(name).unwrap(), down);
            look(&mut bench, now);
        }
    }
    got
}

/// macOS has no code for three Japanese keys, so nobody can send them (rules
/// for them work), and `CapsLock` there has no release.
fn exists_on_a_mac(word: &str) -> bool {
    let (sign, name) = word.split_at(1);
    match name {
        "Henkan" | "Muhenkan" | "KatakanaHiragana" => false,
        "CapsLock" => sign == "+",
        _ => true,
    }
}

/// Win+L locks the screen and the right Alt can be `AltGr`.
fn windows_differs_on_purpose(expected: &[(u64, String)]) -> bool {
    let mut win = false;
    expected.iter().any(|(_, word)| {
        if let Some(sign) = word.strip_suffix("LMeta").or(word.strip_suffix("RMeta")) {
            win = sign == "+";
        }
        word == "+RAlt" || win && word == "+L"
    })
}

fn compare(what: &str, load: impl Fn() -> Loaded, seeds: std::ops::Range<u64>) -> usize {
    let (mut count, mut with_windows) = (0, 0);
    for seed in seeds {
        let steps = typing(seed, 120);
        let expected = run(linux(load()), &steps);
        let on_a_mac = expected.iter().filter(|(_, word)| exists_on_a_mac(word));
        let on_a_mac: Vec<_> = on_a_mac.cloned().collect();
        let mut all = vec![("macOS", &on_a_mac, run(mac(load()), &steps))];
        if !windows_differs_on_purpose(&expected) {
            all.push(("Windows", &expected, run(windows(load()), &steps)));
            with_windows += 1;
        }
        for (system, expected, got) in all {
            let differs = expected.iter().zip(&got).position(|(a, b)| a != b);
            let at = differs.unwrap_or(expected.len().min(got.len()));
            assert!(
                *expected == got,
                "{what}, seed {seed}: {system} differs at {at}: {:?} and {:?}",
                &expected[at.saturating_sub(4)..(at + 4).min(expected.len())],
                &got[at.saturating_sub(4)..(at + 4).min(got.len())],
            );
        }
        count += expected.len();
    }
    assert!(with_windows > 0, "{what}: Windows was never compared");
    count
}

fn text(rules: &str) -> Loaded {
    common::read(&format!("{}{rules}", common::RULES))
}

const JAPANESE: &str = r#"
CapsLock = { tap = "Escape", hold = "LCtrl", after = 200 }
Hangeul = { tap = "Hangeul", hold = "RMeta", after = 180 }
Hanja = { tap = "Hanja", hold_layer = "nav", after = 180 }
Henkan = "Hangeul"
Muhenkan = { tap = "Hanja", hold = "LShift", after = 150 }
KatakanaHiragana = "RShift"
Yen = "Backslash"
Ro = { tap = "Ro", hold = "RShift", after = 200 }
[[keyboard.when]]
layer = "nav"
[keyboard.when.keys]
H = "Left"
J = "Down"
K = "Up"
"#;

const HOME_ROW: &str = r#"
A = { tap = "A", hold = "LMeta", after = 250, typing = "other_hand" }
S = { tap = "S", hold = "LAlt", after = 225 }
D = { tap = "D", hold = "LCtrl", after = 200, pause = 150 }
F = { tap = "F", hold = "LShift", after = 200 }
RShift = { once = "RShift" }
"J+K" = "Escape"
LShift = "LCtrl"
LCtrl = "LShift"
Num1 = { type = ["H", "I"] }
"#;

#[test]
fn settings_files() {
    let mut count = 0;
    for (name, rules) in [("none", ""), ("japanese", JAPANESE), ("home row", HOME_ROW)] {
        count += compare(name, || text(rules), 0..40);
    }
    println!("{count} keys arrived, the same on all three");
    assert!(count > 10_000, "{count}");
}

/// The scripts that keyrx comes with, and the layout of the owner.
#[test]
fn scripts() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut files: Vec<_> = std::fs::read_dir(folder).unwrap().collect();
    files.sort_by_key(|file| file.as_ref().unwrap().file_name());
    let mut read = 0;
    for file in files {
        let file = file.unwrap().path();
        if file.extension().is_none_or(|e| e != "rhai") {
            continue;
        }
        let load = || {
            let files = ProfileFiles::in_this_process();
            files.load(&file, Duration::from_secs(60)).unwrap()
        };
        let count = compare(&file.display().to_string(), load, 0..15);
        println!("{}: {count} keys", file.display());
        read += 1;
    }
    assert_eq!(read, 9);
}

#[test]
fn each_key_by_itself_arrives_as_the_same_key() {
    let mut mac = mac(text("PageUp = \"Home\""));
    for place in Place::all() {
        let key = place.key().unwrap();
        let name = key.name().unwrap();
        if matches!(
            name,
            "PageUp" | "F13" | "F14" | "F15" | "F17" | "F18" | "F19" | "F20"
        ) {
            continue;
        }
        mac.key(key, true);
        mac.key(key, false);
        let expected = match name {
            // Without a rule they are what they are on every Mac.
            "Henkan" | "Muhenkan" | "KatakanaHiragana" => vec![],
            "CapsLock" => vec![(key, true)],
            _ => vec![(key, true), (key, false)],
        };
        let got: Vec<_> = mac.typed();
        let got: Vec<_> = got
            .into_iter()
            .map(|(k, d)| match k.name().unwrap() {
                "F14" => (Key::from_name("ScrollLock").unwrap(), d),
                "F15" => (Key::from_name("Pause").unwrap(), d),
                _ => (k, d),
            })
            .collect();
        assert_eq!(got, expected, "{name}");
    }
}

// The physical left Win and left Command both select mod10. Releasing
// the layer first must still release both numbers, and restore plain W.
#[test]
fn jis_mirror_releases_the_keys_it_pressed() {
    let load = || common::read(include_str!("../../../examples/dvorak_jis_layers.toml"));
    let steps = [
        (10_000, "LMeta", true),
        (10_000, "LMeta", false),
        (10_000, "LMeta", true),
        (10_000, "W", true),
        (10_000, "E", true),
        (10_000, "LMeta", false),
        (10_000, "W", false),
        (10_000, "E", false),
        (10_000, "W", true),
        (10_000, "W", false),
    ];
    for events in [run(windows(load()), &steps), run(mac(load()), &steps)] {
        let keys: Vec<_> = events.iter().map(|(_, key)| key.as_str()).collect();
        assert_eq!(
            keys,
            ["+LMeta", "-LMeta", "+Num0", "+Num9", "-Num0", "-Num9", "+A", "-A"]
        );
    }
}
