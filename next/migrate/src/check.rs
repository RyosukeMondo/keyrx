//! Runs the old and the new engine on the same typing.
//!
//! The typing is made up but aimed: mostly keys that have rules, and often a
//! microsecond before, at, or after a tap-hold limit. Both engines get the
//! same events; the old one also gets a timer tick at every moment the new one
//! says something is due, which is what an ideal host would do.

use std::collections::BTreeMap;
use std::sync::Arc;

use keyrx_core::config::{ConfigRoot, ImeState, KeyCode};
use keyrx_core::runtime::{KeyEvent, Remapper};
use keyrx_engine::{Decision, DeviceId, Emit, Engine, Key, Keymap, Micros, Observer, KEY_NAMES};

use crate::known::{old_key, Known, Watch, World};
use crate::random::Random;

/// Events in one stream; every stream starts with fresh engines.
const STREAM_EVENTS: u64 = 400;

/// What a comparison found.
#[derive(Clone, Debug, Default)]
pub struct Report {
    pub streams: u64,
    /// Key events both engines were compared on.
    pub events: u64,
    /// Keys the new engine sent in them.
    pub sent: u64,
    /// Tap-hold decisions the new engine made in them.
    pub decided: u64,
    /// Streams that ended early because the old engine went wrong.
    pub known: BTreeMap<Known, u64>,
    pub differences: Vec<Difference>,
}

/// The first place where a stream differs.
#[derive(Clone, Debug)]
pub struct Difference {
    pub seed: u64,
    pub event: u64,
    pub old: Vec<Emit>,
    pub new: Vec<Emit>,
    /// The latest events, for a person to read.
    pub before: Vec<String>,
}

impl Report {
    pub fn add(&mut self, other: Self) {
        self.streams += other.streams;
        self.events += other.events;
        self.sent += other.sent;
        self.decided += other.decided;
        for (known, count) in other.known {
            *self.known.entry(known).or_default() += count;
        }
        self.differences.extend(other.differences);
    }
}

/// Compares `old` and `new` on at least `events` key events.
#[must_use]
pub fn check(old: &ConfigRoot, new: &Arc<Keymap>, seed: u64, events: u64) -> Report {
    let mut report = Report::default();
    let mut tried = 0;
    while tried < events && report.differences.len() < 3 {
        let mut stream = Stream::new(old, new, seed.wrapping_add(tried));
        stream.run();
        tried += STREAM_EVENTS;
        report.add(stream.report);
    }
    report
}

#[derive(Default)]
struct Log(Vec<(Micros, DeviceId, Decision)>);

impl Observer for Log {
    const ON: bool = true;
    fn note(&mut self, at: Micros, device: DeviceId, decision: Decision) {
        self.0.push((at, device, decision));
    }
}

struct Stream {
    seed: u64,
    random: Random,
    old: Remapper,
    new: Engine,
    names: Vec<Vec<String>>,
    watches: Vec<Watch>,
    world: World,
    /// Keys worth pressing, and the keys that are down per keyboard.
    keys: Vec<Key>,
    down: Vec<(usize, Key)>,
    most_down: usize,
    now: Micros,
    /// When the engines were last called.
    last: Micros,
    trail: Vec<String>,
    went_wrong: Option<Known>,
    report: Report,
}

/// Names that match the patterns of the configuration, and one that may not.
fn keyboards(keymap: &Keymap) -> Vec<Vec<String>> {
    let mut names: Vec<Vec<String>> = keymap
        .blocks
        .iter()
        .take(3)
        .enumerate()
        .map(|(i, b)| vec![format!("id-{i}"), b.pattern.replace('*', "x")])
        .collect();
    names.push(vec!["id-other".into(), "some other keyboard b".into()]);
    names
}

impl Stream {
    fn new(old: &ConfigRoot, keymap: &Arc<Keymap>, seed: u64) -> Self {
        let mut random = Random(seed);
        let mut new = Engine::new(Arc::clone(keymap));
        let mut old = Remapper::from_blocks(&old.devices);
        let names = keyboards(keymap);
        let mut watches = Vec::new();
        for names in &names {
            let device = new.attach(names.clone());
            watches.push(Watch::new(names.clone(), new.block_of(device)));
            old.route(names.first().map(String::as_str), |_| names.clone());
        }
        let ruled = keymap.blocks.iter().flat_map(|b| b.rules());
        let mut keys: Vec<Key> = ruled.map(|r| r.key).collect();
        for _ in 0..=keys.len() / 4 {
            keys.extend(random.pick(KEY_NAMES).map(|(id, _)| Key(id)));
        }
        keys.retain(|&k| old_key(k).is_some());
        let most_down = random.pick(&[2, 3, 4, 4, 6, 40]).unwrap_or(4);
        Self {
            seed,
            random,
            old,
            new,
            names,
            watches,
            world: World {
                layers: vec![false; keymap.layers.len()],
                ..World::default()
            },
            keys,
            down: Vec::new(),
            most_down,
            now: 1_000_000,
            last: 0,
            trail: Vec::new(),
            went_wrong: None,
            report: Report {
                streams: 1,
                ..Report::default()
            },
        }
    }

    fn run(&mut self) {
        for event in 0..STREAM_EVENTS {
            self.pass_time();
            if self.random.chance(1) {
                self.switch_ime();
            }
            let Some((device, key, press)) = self.choose() else {
                continue;
            };
            if !self.compare(event, self.now, Some((device, key, press))) {
                return;
            }
        }
        while let Some((device, key)) = self.down.pop() {
            self.now += 1_000;
            if !self.compare(STREAM_EVENTS, self.now, Some((device, key, false))) {
                return;
            }
        }
        self.now += 100_000_000;
        self.compare(STREAM_EVENTS, self.now, None);
        let stuck: Vec<Key> = self.new.held().collect();
        // An endless one-shot may still wait for its key.
        let waits = self.trail.iter().any(|t| t.contains("Latched"));
        if !stuck.is_empty() && !waits {
            self.differ(STREAM_EVENTS, Vec::new(), Vec::new(), "keys are stuck");
        }
    }

    fn pass_time(&mut self) {
        let due = self.new.next_deadline();
        let r = &mut self.random;
        self.now = match (r.below(10), due) {
            (0..=2, Some(due)) => due.saturating_add(r.below(3)).saturating_sub(1),
            (0..=5, _) => self.now + r.below(30_000),
            (6 | 7, _) => self.now + r.below(150_000),
            (8, _) => self.now + r.below(700_000),
            _ => self.now,
        }
        .max(self.now);
    }

    fn switch_ime(&mut self) {
        self.world.ime = self.random.chance(50);
        self.world.language = if self.random.chance(50) { "ja" } else { "en" }.into();
        self.new.set_ime(self.world.ime, &self.world.language);
        let ime = ImeState {
            active: self.world.ime,
            language: self.world.language.clone(),
        };
        for state in self.old.states_mut() {
            state.set_ime_state(ime.clone());
        }
    }

    fn choose(&mut self) -> Option<(usize, Key, bool)> {
        let full = self.down.len() >= self.most_down;
        if !self.down.is_empty() && (full || self.random.chance(45)) {
            let at = self.random.below(self.down.len() as u64);
            let (device, key) = self.down.swap_remove(usize::try_from(at).ok()?);
            return Some((device, key, false));
        }
        let device = if self.random.chance(80) {
            0
        } else {
            usize::try_from(self.random.below(self.names.len() as u64)).ok()?
        };
        let key = self.random.pick(&self.keys)?;
        if self.down.contains(&(device, key)) {
            return None;
        }
        self.down.push((device, key));
        Some((device, key, true))
    }

    /// Lets time pass until `now`, then sends `event`. `false` ends the stream.
    fn compare(&mut self, at: u64, now: Micros, event: Option<(usize, Key, bool)>) -> bool {
        while let Some(due) = self.new.next_deadline().filter(|&due| due <= now) {
            // A key that waited can be overdue already.
            let due = due.max(self.last);
            self.last = due;
            let ids = (0..).map(DeviceId).take(self.names.len());
            let due_now = ids.filter_map(|id| self.new.next_deadline_of(id));
            if due_now.filter(|&other| other <= due).count() > 1 {
                self.went_wrong = self.went_wrong.or(Some(Known::KeyboardsInHashOrder));
            }
            // A key that waited can itself be overdue once it is handled. The
            // old engine notices that at its next tick, a moment later.
            let mut old = self.old.tick(due);
            for _ in 0..32 {
                old.extend(self.old.tick(due));
            }
            let mut new = Vec::new();
            self.watched(|engine, note| engine.advance(due, &mut new, note));
            if !self.same(at, &old, new, "time") {
                return false;
            }
        }
        let Some((device, key, press)) = event else {
            return true;
        };
        self.last = now;
        let Some(old) = self.old_event(device, key, press, now) else {
            return true;
        };
        let mut new = Vec::new();
        let id = DeviceId(u16::try_from(device).unwrap_or(u16::MAX));
        self.watched(|engine, note| engine.key(now, id, key, press, &mut new, note));
        self.report.events += 1;
        let arrow = if press { "down" } else { "up" };
        let name = key.name().unwrap_or("?");
        self.trail.push(format!(
            "{now} keyboard {device}: {name} {arrow} -> {new:?}"
        ));
        self.same(at, &old, new, "event")
    }

    fn old_event(
        &mut self,
        device: usize,
        key: Key,
        press: bool,
        now: u64,
    ) -> Option<Vec<KeyEvent>> {
        let code: KeyCode = old_key(key)?;
        let event = if press {
            KeyEvent::press(code)
        } else {
            KeyEvent::release(code)
        };
        let names = self.names.get(device)?;
        let event = event
            .with_timestamp(now)
            .with_device_id(names.first()?.clone());
        let ime = ImeState {
            active: self.world.ime,
            language: self.world.language.clone(),
        };
        let done = self.old.process(event, |_| names.clone(), Some(ime));
        Some(done.outputs)
    }

    /// Runs the new engine and looks for known defects of the old one in what
    /// it decided.
    fn watched(&mut self, run: impl FnOnce(&mut Engine, &mut Log)) {
        let mut decisions = Log::default();
        run(&mut self.new, &mut decisions);
        let keymap = self.new.keymap();
        for (at, device, decision) in decisions.0 {
            self.report.decided += u64::from(matches!(decision, Decision::Decided { .. }));
            if let Decision::Layer { layer, on } = decision {
                self.world.layer(layer, on);
            }
            if let Some(watch) = self.watches.get_mut(usize::from(device.0)) {
                let known = watch.see(keymap, &self.world, decision);
                self.went_wrong = self.went_wrong.or(known);
            }
            self.trail.push(format!("    {at} {decision:?}"));
        }
    }

    fn same(&mut self, at: u64, old: &[KeyEvent], new: Vec<Emit>, what: &str) -> bool {
        self.report.sent += new.len() as u64;
        if let Some(known) = self.went_wrong {
            *self.report.known.entry(known).or_default() += 1;
            return false;
        }
        let old: Vec<Emit> = old
            .iter()
            .map(|e| Emit {
                key: crate::convert::key(e.keycode()),
                press: e.is_press(),
            })
            .collect();
        if old == new {
            return true;
        }
        self.differ(at, old, new, what);
        false
    }

    fn differ(&mut self, event: u64, old: Vec<Emit>, new: Vec<Emit>, what: &str) {
        let from = self.trail.len().saturating_sub(60);
        let mut before = self.trail.split_off(from);
        before.push(format!("differs at {what}"));
        self.report.differences.push(Difference {
            seed: self.seed,
            event,
            old,
            new,
            before,
        });
    }
}
