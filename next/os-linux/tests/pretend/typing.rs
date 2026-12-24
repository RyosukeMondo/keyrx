//! Made-up typing, aimed at the rules of a profile.

use std::sync::Arc;

use keyrx_engine::{Decision, DeviceId, Engine, Key, Keymap, Micros, Observer, KEY_NAMES};
use keyrx_migrate::known::{old_key, Watch, World};
use keyrx_migrate::random::Random;

use super::{key, DANGEROUS};

/// No event is closer than this to the end of a time limit, so that a computer
/// with other work does not change what is meant.
const MARGIN: Micros = 8_000;

const TRIES: usize = 60;

/// Wait this long, then press or release a key.
pub type Step = (Micros, Key, bool);

/// The rules as the text of a settings file.
pub fn settings(keymap: &Keymap) -> String {
    let whole = keyrx_profile::Loaded {
        keymap: keymap.clone(),
        form: keyrx_profile::Form::Settings,
        notes: Vec::new(),
        places: keyrx_profile::Places::default(),
    };
    keyrx_profile::editable_copy(&whole, "for a test").unwrap()
}

#[derive(Default)]
struct Log(Vec<Decision>);

impl Observer for Log {
    const ON: bool = true;
    fn note(&mut self, _: Micros, _: DeviceId, decision: Decision) {
        self.0.push(decision);
    }
}

/// The new engine and its clock, which run ahead of the real typing.
#[derive(Clone)]
struct Sketch {
    engine: Engine,
    keyboard: DeviceId,
    watch: Watch,
    world: World,
    now: Micros,
    down: Vec<Key>,
    /// The old engine has a known defect that this typing leads into, or a
    /// limit is too near.
    bad: bool,
}

impl Sketch {
    fn new(keymap: &Arc<Keymap>, name: &str) -> Self {
        let mut engine = Engine::new(Arc::clone(keymap));
        let names = vec![name.to_owned()];
        let keyboard = engine.attach(names.clone());
        let layers = vec![false; keymap.layers.len()];
        Self {
            watch: Watch::new(names, engine.block_of(keyboard)),
            engine,
            keyboard,
            world: World {
                layers,
                ..World::default()
            },
            now: 1_000_000,
            down: Vec::new(),
            bad: false,
        }
    }

    fn call(&mut self, run: impl FnOnce(&mut Engine, &mut Log)) {
        let mut log = Log::default();
        run(&mut self.engine, &mut log);
        self.watch.next_call();
        for decision in log.0 {
            if let Decision::Layer { layer, on } = decision {
                self.world.layer(layer, on);
            }
            let keymap = self.engine.keymap();
            let known = self.watch.see(keymap, &self.world, decision);
            self.bad |= known.is_some();
        }
    }

    fn pass(&mut self, time: Micros) {
        let until = self.now + time;
        while let Some(due) = self.engine.next_deadline() {
            self.bad |= due.abs_diff(until) < MARGIN;
            if due > until {
                break;
            }
            self.call(|engine, log| engine.advance(due, &mut Vec::new(), log));
        }
        self.now = until;
    }

    fn step(&mut self, (wait, key, press): Step) {
        self.pass(wait);
        let (now, keyboard) = (self.now, self.keyboard);
        self.call(|engine, log| engine.key(now, keyboard, key, press, &mut Vec::new(), log));
        self.down.retain(|k| *k != key);
        if press {
            self.down.push(key);
        }
        let chord = ["LCtrl", "RCtrl", "Escape"].map(super::key);
        self.bad |= chord.iter().all(|k| self.down.contains(k));
    }

    /// Whether all goes well when every key is let go after it.
    fn ends_well(mut self) -> bool {
        self.pass(20_000_000);
        while let Some(&key) = self.down.last() {
            self.step((20_000, key, false));
        }
        self.pass(20_000_000);
        !self.bad
    }
}

fn pick(r: &mut Random, sketch: &Sketch, keys: &[Key], most_down: usize) -> Step {
    let due = sketch.engine.next_deadline();
    let wait = match (r.below(10), due) {
        (0 | 1, Some(due)) => (due + 10_000 + r.below(10_000)).saturating_sub(sketch.now),
        (2 | 3, Some(due)) => due.saturating_sub(sketch.now + 10_000 + r.below(10_000)),
        (4, _) => 0,
        (5..=8, _) => r.below(30_000),
        _ => r.below(150_000),
    };
    let full = sketch.down.len() >= most_down;
    let release = full || r.chance(45);
    if let Some(key) = r.pick(&sketch.down).filter(|_| release) {
        return (wait, key, false);
    }
    let key = r.pick(keys).unwrap();
    (wait, key, !sketch.down.contains(&key))
}

/// Typing on the keyboard called `name` that uses the rules of `keymap`. It
/// ends with all keys up, and does not lead into defects the old engine is
/// known for.
pub fn plan(keymap: &Arc<Keymap>, name: &str, seed: u64, events: usize) -> Vec<Step> {
    let mut r = Random(seed);
    let mut sketch = Sketch::new(keymap, name);
    let block = sketch.engine.block_of(sketch.keyboard).unwrap();
    let rules = keymap.blocks[block].rules();
    let mut keys: Vec<Key> = rules.iter().map(|rule| rule.key).collect();
    for _ in 0..=keys.len() / 4 {
        keys.extend(r.pick(KEY_NAMES).map(|(id, _)| Key(id)));
    }
    // The pause key belongs to the service.
    let not_these = DANGEROUS.map(key).into_iter().chain([key("Pause")]);
    let not_these: Vec<Key> = not_these.collect();
    keys.retain(|k| old_key(*k).is_some() && !not_these.contains(k));
    let mut steps = Vec::new();
    while steps.len() < events || !sketch.down.is_empty() {
        let most_down = if steps.len() < events { 4 } else { 0 };
        let good = (0..TRIES).find_map(|_| {
            let step = pick(&mut r, &sketch, &keys, most_down);
            let mut next = sketch.clone();
            next.step(step);
            (!next.bad && next.clone().ends_well()).then_some((step, next))
        });
        let (step, next) = good.expect("something to type");
        steps.push(step);
        sketch = next;
    }
    steps
}
