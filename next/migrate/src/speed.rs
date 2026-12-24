//! How long each engine takes for one key event.

use std::hint::black_box;
use std::sync::Arc;
use std::time::Instant;

use keyrx_core::config::ConfigRoot;
use keyrx_core::runtime::{KeyEvent, Remapper};
use keyrx_engine::{Decision, DeviceId, Engine, Key, Keymap, Micros, Observer, Silent};

use crate::known::old_key;
use crate::random::Random;

/// Nanoseconds for one event, over many.
#[derive(Clone, Copy, Debug)]
pub struct Cost {
    pub mean: u64,
    pub median: u64,
    /// 999 of 1000 events take at most this.
    pub p999: u64,
}

struct Typed {
    at: Micros,
    key: Key,
    press: bool,
}

/// Keeps decisions as a recorder of decisions would.
struct Keeps(Vec<(Micros, DeviceId, Decision)>);

impl Observer for Keeps {
    const ON: bool = true;
    fn note(&mut self, at: Micros, device: DeviceId, decision: Decision) {
        self.0.push((at, device, decision));
    }
}

/// Somebody typing: letters mostly, half of the other keys those with rules,
/// each down for 60 to 140 ms and overlapping the next now and then.
fn typing(keymap: &Keymap, count: usize) -> Vec<Typed> {
    let mut random = Random(7);
    let letters: Vec<Key> = ('A'..='Z')
        .filter_map(|c| Key::from_name(&c.to_string()))
        .collect();
    let ruled = keymap.blocks.iter().flat_map(|b| b.rules()).map(|r| r.key);
    let ruled: Vec<Key> = ruled.filter(|&k| old_key(k).is_some()).collect();
    let mut events = Vec::with_capacity(count + 1);
    let mut now = 0;
    while events.len() < count {
        let from = if random.chance(80) || ruled.is_empty() {
            &letters
        } else {
            &ruled
        };
        let Some(key) = random.pick(from) else { break };
        now += 90_000 + random.below(120_000);
        let release = now + 60_000 + random.below(80_000);
        events.push(Typed {
            at: now,
            key,
            press: true,
        });
        events.push(Typed {
            at: release,
            key,
            press: false,
        });
    }
    // Overlapping presses come out of order; a stable sort keeps the pairs.
    events.sort_by_key(|e| e.at);
    events
}

/// Runs `each` for every event and measures it.
fn measure(events: &[Typed], mut each: impl FnMut(&Typed)) -> Cost {
    let mut times: Vec<u64> = events
        .iter()
        .map(|event| {
            let start = Instant::now();
            each(event);
            u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX)
        })
        .collect();
    let mean = times.iter().sum::<u64>() / (times.len().max(1) as u64);
    times.sort_unstable();
    let at = |thousandth: usize| times.get(times.len() * thousandth / 1000).copied();
    Cost {
        mean,
        median: at(500).unwrap_or(0),
        p999: at(999).unwrap_or(0),
    }
}

/// `(name, cost)` of measuring nothing, the old engine, the new one, and the
/// new one while decisions are kept.
#[must_use]
pub fn speed(old: &ConfigRoot, new: &Arc<Keymap>, count: usize) -> Vec<(&'static str, Cost)> {
    let events = typing(new, count);
    let names = || vec!["id-0".to_owned(), "USB Keyboard".to_owned()];
    let nothing = measure(&events, |event| {
        black_box(event.at);
    });

    let mut remapper = Remapper::from_blocks(&old.devices);
    let before = measure(&events, |event| {
        black_box(remapper.tick(event.at));
        let Some(code) = old_key(event.key) else {
            return;
        };
        let input = if event.press {
            KeyEvent::press(code)
        } else {
            KeyEvent::release(code)
        };
        let input = input.with_timestamp(event.at).with_device_id("id-0".into());
        black_box(remapper.process(input, |_| names(), None));
    });

    let engine = || {
        let mut engine = Engine::new(Arc::clone(new));
        (engine.attach(names()), engine)
    };
    let mut sent = Vec::with_capacity(16);
    let (device, mut quiet) = engine();
    let after = measure(&events, |e| {
        sent.clear();
        quiet.key(e.at, device, e.key, e.press, &mut sent, &mut Silent);
        black_box(&sent);
    });
    let (device, mut watched) = engine();
    let mut keeps = Keeps(Vec::with_capacity(64));
    let recorded = measure(&events, |e| {
        sent.clear();
        keeps.0.clear();
        watched.key(e.at, device, e.key, e.press, &mut sent, &mut keeps);
        black_box((&sent, &keeps.0));
    });
    vec![
        ("the clock itself", nothing),
        ("old engine", before),
        ("new engine", after),
        ("new engine, reasons kept", recorded),
    ]
}
