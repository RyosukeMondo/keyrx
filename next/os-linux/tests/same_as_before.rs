//! The whole way through the new service, compared to the old engine: the same
//! typing on a pretend keyboard has to give the same keys in the same order.
//!
//! The old engine gets the times at which the typing really happened, and a
//! timer tick every 0.1 ms. The typing is planned with the new engine only to
//! stay away from defects the old one is known for (`keyrx-migrate`).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

mod pretend;

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use keyrx_core::config::ConfigRoot;
use keyrx_core::runtime::{KeyEvent, Remapper};
use keyrx_engine::{Key, Keymap};
use keyrx_migrate::known::old_key;
use keyrx_migrate::{convert, load};
use pretend::service::Service;
use pretend::typing::{plan, Step};
use pretend::{pause, unique, Pretend};

const EVENTS: usize = 400;
const TICK: u64 = 100;

/// Types it and returns when each event was written, in microseconds.
fn type_it(keyboard: &mut Pretend, steps: &[Step]) -> Vec<u64> {
    let start = Instant::now();
    let mut due = Duration::from_secs(1);
    let written = steps.iter().map(|&(wait, key, press)| {
        due += Duration::from_micros(wait);
        let since = start.elapsed() + Duration::from_secs(1);
        std::thread::sleep(due.saturating_sub(since));
        keyboard.key(key.name().unwrap(), press);
        let at = start.elapsed() + Duration::from_secs(1);
        u64::try_from(at.as_micros()).unwrap()
    });
    written.collect()
}

/// What the old engine sends for it.
fn from_old(old: &ConfigRoot, name: &str, steps: &[Step], times: &[u64]) -> Vec<String> {
    let mut old = Remapper::from_blocks(&old.devices);
    let mut sent = Vec::new();
    let mut now = 1_000_000;
    let mut pass = |old: &mut Remapper, until: u64, sent: &mut Vec<KeyEvent>| {
        while now < until {
            now = until.min(now + TICK);
            sent.extend(old.tick(now));
        }
    };
    for (&(_, key, press), &at) in steps.iter().zip(times) {
        pass(&mut old, at, &mut sent);
        let code = old_key(key).unwrap();
        let event = if press {
            KeyEvent::press(code)
        } else {
            KeyEvent::release(code)
        };
        let event = event.with_timestamp(at).with_device_id(name.into());
        sent.extend(old.process(event, |_| vec![name.into()], None).outputs);
    }
    pass(&mut old, times.last().unwrap() + 2_000_000, &mut sent);
    let word = |e: &KeyEvent| {
        let sign = if e.is_press() { '+' } else { '-' };
        format!("{sign}{}", Key(e.keycode() as u16).name().unwrap())
    };
    sent.iter().map(word).collect()
}

/// Returns how many keys the service sent, and where it first differs.
fn compare(old: &ConfigRoot, tag: &str, seed: u64) -> (usize, Option<usize>, [String; 2]) {
    let text = keyrx_config::write(&convert(old).keymap).unwrap();
    let new: Arc<Keymap> = Arc::new(keyrx_config::parse(&text).unwrap());
    let mut keyboard = Pretend::named(&unique(tag));
    let steps = plan(&new, &keyboard.name, seed, EVENTS);
    let service = Service::start(&keyboard, &text);
    let mut out = service.output();
    let times = type_it(&mut keyboard, &steps);
    pause(2_000);
    let new = out.typed();
    let new: Vec<&str> = new.split_whitespace().collect();
    let old = from_old(old, &keyboard.name, &steps, &times);
    let longest = old.len().max(new.len());
    let at = (0..longest).find(|&i| old.get(i).map(String::as_str) != new.get(i).copied());
    let around = |i: usize| i.saturating_sub(5)..i + 5;
    let part = |all: &[&str]| {
        let range = around(at.unwrap_or(0));
        let part = all.iter().skip(range.start).take(range.len());
        part.copied().collect::<Vec<_>>().join(" ")
    };
    let old: Vec<&str> = old.iter().map(String::as_str).collect();
    (new.len(), at, [part(&old), part(&new)])
}

fn example(file: &str, tag: &str) {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let old = load(&examples.join(file)).unwrap();
    for seed in [1, 2] {
        let (sent, differs, [before, now]) = compare(&old, tag, seed);
        assert_eq!(differs, None, "{file} {seed}\nold: {before}\nnew: {now}");
        assert!(sent >= EVENTS / 2, "{file}: only {sent} keys");
        println!("{file} {tag:?}: {EVENTS} key events typed, {sent} sent, all the same");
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
            let (sent, differs, _) = compare(&old, "any", 1);
            assert_eq!(differs, None, "profile {number} differs at this key");
            println!("profile {number}: {EVENTS} key events typed, {sent} sent, all the same");
            compared += 1;
        }
    }
    assert!(compared > 0);
}
