//! The whole way through the new service, compared to the old engine: the same
//! typing on a pretend keyboard has to give the same keys in the same order, and
//! in time.
//!
//! The old engine gets the times at which the typing really happened, and a
//! timer tick every 0.1 ms. The typing is planned with the new engine only to
//! stay away from defects the old one is known for and from rules that changed
//! on purpose (`keyrx-migrate`).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

mod pretend;

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use keyrx_core::config::ConfigRoot;
use keyrx_core::runtime::{KeyEvent, Remapper};
use keyrx_engine::{Key, Keymap};
use keyrx_migrate::known::old_key;
use keyrx_migrate::{convert, load};
use pretend::service::{Service, KEYRX};
use pretend::typing::{plan, settings, Step};
use pretend::{pause, unique, word, Pretend, Seen};

const EVENTS: usize = 400;
const TICK: u64 = 100;

/// A key like `+A`, and when it was sent, in microseconds.
type Sent = (u64, String);

/// Types it. Returns the wall clock at 1 s, and when each event was written.
fn type_it(keyboard: &mut Pretend, steps: &[Step]) -> (SystemTime, Vec<u64>) {
    let (wall, start) = (SystemTime::now(), Instant::now());
    let mut due = Duration::from_secs(1);
    let written = steps.iter().map(|&(wait, key, press)| {
        due += Duration::from_micros(wait);
        let since = start.elapsed() + Duration::from_secs(1);
        std::thread::sleep(due.saturating_sub(since));
        keyboard.key(key.name().unwrap(), press);
        let at = start.elapsed() + Duration::from_secs(1);
        u64::try_from(at.as_micros()).unwrap()
    });
    (wall, written.collect())
}

/// What the old engine sends for it.
fn from_old(old: &ConfigRoot, name: &str, steps: &[Step], times: &[u64]) -> Vec<Sent> {
    let mut old = Remapper::from_blocks(&old.devices);
    let word = |at: u64, e: &KeyEvent| {
        let sign = if e.is_press() { '+' } else { '-' };
        (
            at,
            format!("{sign}{}", Key(e.keycode() as u16).name().unwrap()),
        )
    };
    let mut now = 1_000_000;
    let mut pass = |old: &mut Remapper, until: u64, sent: &mut Vec<Sent>| {
        while now < until {
            now = until.min(now + TICK);
            sent.extend(old.tick(now).iter().map(|e| word(now, e)));
        }
    };
    let mut sent = Vec::new();
    for (&(_, key, press), &at) in steps.iter().zip(times) {
        pass(&mut old, at, &mut sent);
        let code = old_key(key).unwrap();
        let event = if press {
            KeyEvent::press(code)
        } else {
            KeyEvent::release(code)
        };
        let event = event.with_timestamp(at).with_device_id(name.into());
        let done = old.process(event, |_| vec![name.into()], None);
        sent.extend(done.outputs.iter().map(|e| word(at, e)));
    }
    pass(&mut old, times.last().unwrap() + 2_000_000, &mut sent);
    sent
}

struct Compared {
    sent: usize,
    /// The first key that is different.
    differs: Option<usize>,
    /// A few keys around it, of the old engine and of the service.
    around: [String; 2],
    /// How much later than the old engine the service sent each key, sorted.
    late: Vec<Duration>,
}

impl Compared {
    /// Not one that waits for the next key instead of its time. Some slack is
    /// for a computer with other work.
    fn is_in_time(&self) -> bool {
        self.late[self.late.len() * 98 / 100] < Duration::from_millis(8)
    }

    fn say(&self, what: &str) {
        let [half, worst] = [self.late.len() / 2, self.late.len() - 1].map(|i| self.late[i]);
        let sent = self.sent;
        println!(
            "{what}: {EVENTS} key events typed, {sent} sent, all the same, \
             later by {half:?} (half) and {worst:?} (worst)"
        );
    }
}

/// `script`: the service gets this file as it is, not the converted rules.
fn compare(old: &ConfigRoot, script: Option<&Path>, tag: &str, seed: u64) -> Compared {
    let new: Arc<Keymap> = Arc::new(convert(old).keymap);
    let mut keyboard = Pretend::named(&unique(tag));
    let steps = plan(&new, &keyboard.name, seed, EVENTS);
    let service = Service::new(KEYRX.as_ref(), &keyboard, &[]);
    match script {
        Some(file) => service.file("first.rhai", &std::fs::read_to_string(file).unwrap()),
        None => service.profile("first", &settings(&new)),
    }
    service.use_and_keep("first");
    service.wait_until_held();
    let mut out = service.output();
    let (wall, times) = type_it(&mut keyboard, &steps);
    pause(2_000);
    let told = |seen: &Seen| {
        let since = seen.0.duration_since(wall).unwrap_or_default();
        let at = u64::try_from(since.as_micros()).unwrap() + 1_000_000;
        (at, word(seen))
    };
    let new: Vec<Sent> = out.look().iter().map(told).collect();
    let old = from_old(old, &keyboard.name, &steps, &times);
    let key = |all: &[Sent], i: usize| all.get(i).map(|(_, word)| word.clone());
    let longest = old.len().max(new.len());
    let differs = (0..longest).find(|&i| key(&old, i) != key(&new, i));
    let from = differs.unwrap_or(0).saturating_sub(5);
    let part = |all: &[Sent]| {
        let part = (from..from + 10).filter_map(|i| key(all, i));
        part.collect::<Vec<_>>().join(" ")
    };
    let pairs = old.iter().zip(&new);
    let late = pairs.map(|((old, _), (new, _))| Duration::from_micros(new.saturating_sub(*old)));
    let mut late: Vec<_> = late.collect();
    late.sort_unstable();
    Compared {
        sent: new.len(),
        differs,
        around: [part(&old), part(&new)],
        late,
    }
}

fn example(file: &str, tag: &str) {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let script = examples.join(file);
    let old = load(&script).unwrap();
    for seed in [1, 2] {
        let done = compare(&old, Some(&script), tag, seed);
        assert_eq!(done.differs, None, "{file} {seed}: {:#?}", done.around);
        assert!(done.sent >= EVENTS / 2, "{file}: only {} keys", done.sent);
        assert!(done.is_in_time(), "{file} {seed}: {:?}", done.late);
        done.say(&format!("{file} {tag:?}"));
    }
}

macro_rules! examples {
    ($($name:ident: $file:literal on $tag:literal;)*) => {$(
        #[test]
        #[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
        fn $name() {
            example($file, $tag);
        }
    )*};
}

examples! {
    example_1: "01-simple-remap.rhai" on "any";
    example_2: "02-capslock-escape.rhai" on "any";
    example_3: "03-vim-navigation.rhai" on "any";
    example_4: "04-dual-function-keys.rhai" on "any";
    example_5_laptop: "05-multiple-devices.rhai" on "My Laptop Keyboard";
    example_5_keychron: "05-multiple-devices.rhai" on "Keychron K2";
    example_5_other: "05-multiple-devices.rhai" on "any";
    example_6: "06-advanced-layers.rhai" on "any";
    example_7: "07-home-row-mods.rhai" on "any";
    example_8: "08-one-handed.rhai" on "any";
    user_layout: "user_layout.rhai" on "any";
}

/// No example is forgotten.
#[test]
fn every_example_is_compared() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let this = include_str!("same_as_before.rs");
    for entry in std::fs::read_dir(examples).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        let missing = name.ends_with(".rhai") && !this.contains(&format!("\"{name}\""));
        assert!(!missing, "{name}");
    }
}

/// The owner's own profiles, from a folder that is not in the repository. It
/// says only numbers about them.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn profiles_of_the_owner() {
    let Some(folder) = std::env::var_os("KEYRX_OWNER_CONFIG") else {
        println!("KEYRX_OWNER_CONFIG is not set: no profile of the owner was compared");
        return;
    };
    let mut files = Vec::new();
    let mut folders = vec![std::path::PathBuf::from(folder)];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "rhai" || e == "krx") {
                files.push(path);
            }
        }
    }
    files.sort();
    assert!(!files.is_empty());
    let mut compared = 0;
    for (number, file) in files.iter().enumerate() {
        let Ok(old) = load(file) else {
            println!("profile {number}: the old compiler does not read it");
            continue;
        };
        // Each block for itself and for any keyboard: a pretend keyboard must
        // not have the name of a real one.
        for block in 0..old.devices.len() {
            let mut old = old.clone();
            old.devices = vec![old.devices.swap_remove(block)];
            old.devices[0].identifier.pattern = "*".into();
            let done = compare(&old, None, "any", 1);
            assert_eq!(done.differs, None, "profile {number} differs at this key");
            assert!(done.is_in_time(), "profile {number} is late");
            done.say(&format!("profile {number}"));
            compared += 1;
        }
    }
    assert!(compared > 0);
}
