//! Runs the old and the new engine on the same typing.
//!
//! The typing is made up but aimed: mostly keys that have rules, and often a
//! moment before, at, or after a tap-hold limit. Both engines get the same
//! events; the old one also gets timer ticks at every moment the new one says
//! something is due, which is what an ideal host would do.
//!
//! The old engine has [`Known`] defects. A stream looks ahead with a copy of
//! the new engine and types something else when the old one would go wrong, so
//! that nearly all streams are compared to their end. Not typed: auto-repeat,
//! which the old Linux daemon drops before its engine.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use keyrx_core::config::{ConfigRoot, ImeState, KeyCode};
use keyrx_core::runtime::{KeyEvent, Remapper};
use keyrx_engine::{Decision, DeviceId, Emit, Engine, Key, Keymap, Micros, RuleId, KEY_NAMES};

use crate::ahead::{device_id, on_grid, watch, Ahead, Log, Typed};
use crate::keyboards::{keyboards, languages, GRIDS};
use crate::known::{old_key, Known, Watch, World};
use crate::random::Random;

/// Events in one stream; every stream starts with fresh engines.
const STREAM_EVENTS: u64 = 400;

/// Tries to type something that does not lead into a known defect.
const TRIES: usize = 12;

/// What a comparison found.
#[derive(Clone, Debug, Default)]
pub struct Report {
    pub streams: u64,
    /// Streams compared from the first event to the last.
    pub whole: u64,
    /// Key events both engines were compared on.
    pub events: u64,
    /// Keys the new engine sent in them.
    pub sent: u64,
    /// Tap-hold decisions the new engine made in them.
    pub decided: u64,
    /// Streams that ended early because the old engine went wrong.
    pub known: BTreeMap<Known, u64>,
    pub differences: Vec<Difference>,
    /// Rules that were used, by block.
    pub used: BTreeSet<(usize, RuleId)>,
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
        self.whole += other.whole;
        self.events += other.events;
        self.sent += other.sent;
        self.decided += other.decided;
        for (known, count) in other.known {
            *self.known.entry(known).or_default() += count;
        }
        self.differences.extend(other.differences);
        self.used.extend(other.used);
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
    languages: Vec<String>,
    /// Times of keyboard N leave the remainder N.
    grid: Micros,
    most_down: usize,
    now: Micros,
    /// Waiting times are divided by this: some streams are very fast.
    speed: u64,
    trail: Vec<String>,
    went_wrong: Option<Known>,
    report: Report,
}

impl Stream {
    fn new(old: &ConfigRoot, keymap: &Arc<Keymap>, seed: u64) -> Self {
        let mut random = Random(seed);
        let mut new = Engine::new(Arc::clone(keymap));
        let mut old = Remapper::from_blocks(&old.devices);
        let names = keyboards(keymap);
        let enough = |grid: &u64| *grid >= names.len() as u64;
        let grid = GRIDS.into_iter().find(enough).unwrap_or(1000);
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
        let speed = random.pick(&[1, 1, 1, 20]).unwrap_or(1);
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
            languages: languages(keymap),
            grid,
            most_down,
            now: 1_000_000,
            speed,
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
            if self.random.chance(1) {
                self.switch_ime();
            }
            let (now, typed) = self.choose();
            self.now = now;
            if let Some((device, key, press)) = typed {
                if press {
                    self.down.push((device, key));
                } else {
                    self.down.retain(|d| *d != (device, key));
                }
            }
            if !self.compare(event, now, typed) {
                return;
            }
        }
        while let Some((device, key)) = self.down.pop() {
            self.now = on_grid(self.now + 1_000, device, self.grid);
            if !self.compare(STREAM_EVENTS, self.now, Some((device, key, false))) {
                return;
            }
        }
        self.now += 100_000_000;
        if !self.compare(STREAM_EVENTS, self.now, None) {
            return;
        }
        self.report.whole += 1;
        let stuck: Vec<Key> = self.new.held().collect();
        // An endless one-shot may still wait for its key.
        let waits = self.trail.iter().any(|t| t.contains("Latched"));
        if !stuck.is_empty() && !waits {
            self.differ(STREAM_EVENTS, Vec::new(), Vec::new(), "keys are stuck");
        }
    }

    /// What to type next and when: something that keeps the old engine right,
    /// if there is such a thing.
    fn choose(&mut self) -> (Micros, Option<Typed>) {
        let mut choice = (self.now, None);
        for _ in 0..TRIES {
            let typed = self.pick();
            let device = typed.map_or(0, |(device, ..)| device);
            choice = (self.pass_time(device), typed);
            if !self.would_go_wrong(choice.0, typed) {
                break;
            }
        }
        choice
    }

    /// Whether the old engine would go wrong, now or when nothing else is typed
    /// after it: tried on a copy of the new one.
    fn would_go_wrong(&self, now: Micros, typed: Option<Typed>) -> bool {
        let ahead = Ahead::new(&self.new, &self.watches, &self.world);
        ahead.goes_wrong(now, typed, self.down.clone(), self.grid)
    }

    fn pass_time(&mut self, device: usize) -> Micros {
        let due = self.new.next_deadline();
        let (r, grid) = (&mut self.random, self.grid);
        let now = match (r.below(10), due) {
            (0..=2, Some(due)) => (due + grid * r.below(3)).saturating_sub(grid),
            (0..=5, _) => self.now + r.below(30_000) / self.speed,
            (6 | 7, _) => self.now + r.below(150_000) / self.speed,
            (8, _) => self.now + r.below(700_000) / self.speed,
            _ => self.now,
        };
        on_grid(now.max(self.now), device, self.grid)
    }

    fn switch_ime(&mut self) {
        self.world.ime = self.random.chance(50);
        let at = self.random.below(self.languages.len() as u64);
        let language = self.languages.get(usize::try_from(at).unwrap_or(0));
        self.world.language = language.cloned().unwrap_or_default();
        let World { ime, language, .. } = &self.world;
        // Everything due by now has happened.
        let (sent, silent) = (&mut Vec::new(), &mut keyrx_engine::Silent);
        self.new.set_ime(self.now, *ime, language, sent, silent);
        let ime = ImeState {
            active: self.world.ime,
            language: self.world.language.clone(),
        };
        for state in self.old.states_mut() {
            state.set_ime_state(ime.clone());
        }
    }

    /// A key to press or release.
    fn pick(&mut self) -> Option<Typed> {
        let full = self.down.len() >= self.most_down;
        if !self.down.is_empty() && (full || self.random.chance(45)) {
            let (device, key) = self.random.pick(&self.down)?;
            return Some((device, key, false));
        }
        let device = if self.random.chance(80) {
            0
        } else {
            usize::try_from(self.random.below(self.names.len() as u64)).ok()?
        };
        let key = self.random.pick(&self.keys)?;
        let is_down = self.down.contains(&(device, key));
        let press = !self.random.chance(2);
        if !press && !is_down && (self.has_rule(key) || self.new.held().any(|held| held == key)) {
            // The engines differ on purpose for these: see `tests/typing.rs`.
            return None;
        }
        (press != is_down).then_some((device, key, press))
    }

    fn has_rule(&self, key: Key) -> bool {
        let mut blocks = self.new.keymap().blocks.iter();
        blocks.any(|b| b.candidates(key).next().is_some())
    }

    /// Lets time pass until `now`, then sends `event`. `false` ends the stream.
    fn compare(&mut self, at: u64, now: Micros, event: Option<Typed>) -> bool {
        while let Some(due) = self.new.next_deadline().filter(|&due| due <= now) {
            let ids = (0..).map(DeviceId).take(self.names.len());
            let due_now = ids.filter_map(|id| self.new.next_deadline_of(id));
            if due_now.filter(|&other| other <= due).count() > 1 {
                self.went_wrong = self.went_wrong.or(Some(Known::KeyboardsInHashOrder));
            }
            let old = self.tick(due);
            let mut new = Vec::new();
            self.watched(|engine, note| engine.advance(due, &mut new, note));
            if !self.same(at, &old, new, "time") {
                return false;
            }
        }
        let Some((device, key, press)) = event else {
            return true;
        };
        let Some(mut old) = self.old_event(device, key, press, now) else {
            return true;
        };
        old.extend(self.tick(now));
        let mut new = Vec::new();
        let id = device_id(device);
        self.watched(|engine, note| engine.key(now, id, key, press, &mut new, note));
        self.report.events += 1;
        let arrow = if press { "down" } else { "up" };
        let name = key.name().unwrap_or("?");
        self.trail.push(format!(
            "{now} keyboard {device}: {name} {arrow} -> {new:?}"
        ));
        self.same(at, &old, new, "event")
    }

    /// The timer of an ideal host. The old engine does one thing per tick.
    fn tick(&mut self, now: Micros) -> Vec<KeyEvent> {
        (0..33).flat_map(|_| self.old.tick(now)).collect()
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
        self.watches.iter_mut().for_each(Watch::next_call);
        for (at, device, decision) in decisions.0 {
            self.report.decided += u64::from(matches!(decision, Decision::Decided { .. }));
            let (watches, world) = (&mut self.watches, &mut self.world);
            let known = watch(watches, self.new.keymap(), world, device, decision);
            if let (Decision::Matched { rule }, Some(block)) = (decision, self.new.block_of(device))
            {
                self.report.used.insert((block, rule));
            }
            self.went_wrong = self.went_wrong.or(known);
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
