//! A live preview of one block.

use std::collections::BTreeMap;
use std::sync::Arc;

use keyrx_engine::{
    Action, Block, Decision, DeviceId, Emit, Ended, Engine, Key, LayerId, Micros, Observer,
    Outcome, RuleId, Silent, KEY_NAMES,
};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use wasm_bindgen::prelude::wasm_bindgen;

use crate::{micros, read, shape};

#[derive(Deserialize)]
struct Context {
    layers: Vec<String>,
    ime: bool,
    language: String,
    app: Option<String>,
    device: String,
    held: Vec<String>,
}

impl Context {
    fn apply(self, engine: &mut Engine, block: usize) -> Result<DeviceId, String> {
        let device = engine.attach_to_block(vec![self.device], Some(block));
        let mut out = Vec::new();
        engine.set_ime(0, self.ime, &self.language, &mut out, &mut Silent);
        let app = self.app.as_ref().map(std::slice::from_ref);
        engine.set_app(0, app, &mut out, &mut Silent);
        for name in self.layers {
            let layers = &engine.keymap().layers;
            let id = layers
                .iter()
                .position(|n| *n == name)
                .and_then(|i| u16::try_from(i).ok())
                .ok_or_else(|| format!("there is no layer \"{name}\""))?;
            engine.begin_with(LayerId(id));
        }

        // A separate keyboard holds these throughout the preview. Even if
        // this block remaps LShift, a requested Shift must still be held.
        if !self.held.is_empty() {
            let source = engine.attach_to_block(Vec::new(), None);
            for name in self.held {
                let key = Key::from_name(&format!("L{name}"))
                    .filter(|key| key.is_modifier())
                    .ok_or_else(|| format!("there is no modifier \"{name}\""))?;
                engine.key(0, source, key, true, &mut out, &mut Silent);
            }
        }
        Ok(device)
    }
}

fn block(engine: &Engine, device: DeviceId) -> Option<&Block> {
    engine.keymap().blocks.get(engine.block_of(device)?)
}

/// The board and the explanation use the same single-key lookup.
fn choice(engine: &Engine, device: DeviceId, key: Key) -> Option<Value> {
    let candidates: Vec<_> = engine
        .candidates(device, key)
        .map(|(rule, failed)| json!({"rule": rule.0, "failed": failed}))
        .collect();
    if candidates.is_empty() {
        return None;
    }
    let rule = engine.rule_for(device, key).map(|r| r.0);
    Some(json!({"rule": rule, "candidates": candidates}))
}

fn chord_groups(block: &Block) -> Vec<Vec<u32>> {
    let mut groups = BTreeMap::<_, Vec<u32>>::new();
    for (id, rule) in block.chords() {
        // J+K and K+J compete. Keep their rules in engine order.
        let mut keys: Vec<_> = rule.keys().collect();
        keys.sort_unstable();
        groups.entry(keys).or_default().push(id.0);
    }
    groups.into_values().filter(|ids| ids.len() > 1).collect()
}

fn active_chords(engine: &Engine, device: DeviceId) -> Vec<u32> {
    engine.active_chords(device).map(|id| id.0).collect()
}

/// One simulated keyboard in the settings viewer.
#[wasm_bindgen]
pub struct Inspector {
    engine: Engine,
    device: DeviceId,
    // A tap-hold or one-shot result can arrive in a later call.
    pending: BTreeMap<RuleId, (Value, Vec<u32>)>,
    latched: BTreeMap<Key, RuleId>,
}

#[wasm_bindgen]
impl Inspector {
    /// Starts at the given zero-based block with the context supplied as JSON.
    ///
    /// # Errors
    ///
    /// Invalid settings, block, context, layer or modifier.
    #[wasm_bindgen(constructor)]
    pub fn new(text: &str, block: usize, context: &str) -> Result<Inspector, String> {
        let keymap = read(text)?;
        if block >= keymap.blocks.len() {
            return Err(format!("there is no keyboard block {block}"));
        }
        let context: Context = serde_json::from_str(context).map_err(|e| e.to_string())?;
        let mut engine = Engine::new(Arc::new(keymap));
        let device = context.apply(&mut engine, block)?;
        Ok(Self {
            engine,
            device,
            pending: BTreeMap::new(),
            latched: BTreeMap::new(),
        })
    }

    /// Active layers, single-key choices and competing chord rules in priority order.
    #[must_use]
    pub fn board(&self) -> String {
        let mut keys = Map::new();
        for &(id, name) in KEY_NAMES {
            if let Some(entry) = choice(&self.engine, self.device, Key(id)) {
                keys.insert(name.into(), entry);
            }
        }
        let names = &self.engine.keymap().layers;
        let layers: Vec<_> = self
            .engine
            .layers_on()
            .filter_map(|id| names.get(usize::from(id.0)))
            .collect();
        let chords = block(&self.engine, self.device)
            .map(chord_groups)
            .unwrap_or_default();
        let active = active_chords(&self.engine, self.device);
        json!({"layers": layers, "keys": keys, "chords": chords, "active_chords": active})
            .to_string()
    }

    /// Press or release at a page time in microseconds. Returns the latest
    /// decision and all presses sent during this call, as JSON. Its `choice`
    /// is the single-key board entry before the action, or null if absent
    /// or if there was no lookup.
    ///
    /// # Errors
    ///
    /// When there is no key called `name`.
    pub fn key(&mut self, at: f64, name: &str, pressed: bool) -> Result<String, String> {
        let key = shape::key(name)?;
        let device = self.device;
        Ok(self.run(at, |engine, at, out, latest| {
            engine.key(at, device, key, pressed, out, latest);
        }))
    }

    /// Let time pass. The result has the same form as [`Inspector::key`].
    pub fn advance(&mut self, at: f64) -> String {
        self.run(at, Engine::advance)
    }

    /// The next timer in the same microseconds, if any.
    #[must_use]
    pub fn next_deadline(&self) -> Option<f64> {
        self.engine.next_deadline().map(|at| at as f64)
    }
}

impl Inspector {
    fn run(
        &mut self,
        at: f64,
        step: impl FnOnce(&mut Engine, Micros, &mut Vec<Emit>, &mut Latest),
    ) -> String {
        let mut out = Vec::new();
        let mut latest = Latest {
            pending: std::mem::take(&mut self.pending),
            latched: std::mem::take(&mut self.latched),
            ..Latest::default()
        };
        let at = Micros::try_from(micros(at)).unwrap_or(0);
        step(&mut self.engine, at, &mut out, &mut latest);
        self.pending = latest.pending;
        self.latched = latest.latched;
        let rule = latest
            .rule
            .and_then(|id| block(&self.engine, self.device)?.rule(id));
        let outcome = latest.outcome.or_else(|| {
            let rule = rule?;
            if rule.is_chord() {
                Some("chord")
            } else if matches!(rule.action, Action::TapHold { .. }) {
                Some("waiting")
            } else {
                None
            }
        });
        let sent: Vec<_> = out
            .iter()
            .filter(|e| e.press)
            .filter_map(|e| e.key.name())
            .collect();
        json!({
            "key": latest.key.and_then(Key::name),
            "rule": latest.rule.map(|id| id.0),
            "choice": latest.choice,
            "active_chords": latest.active_chords,
            "sent": sent,
            "outcome": outcome,
        })
        .to_string()
    }
}

/// The engine can handle several inputs in one call. Follow the input it
/// actually matches, even when a timer or another key woke it up.
#[derive(Default)]
struct Latest {
    input: Option<Key>,
    joining: Option<Vec<u32>>,
    released: Option<RuleId>,
    key: Option<Key>,
    rule: Option<RuleId>,
    outcome: Option<&'static str>,
    choice: Option<Value>,
    active_chords: Option<Vec<u32>>,
    pending: BTreeMap<RuleId, (Value, Vec<u32>)>,
    latched: BTreeMap<Key, RuleId>,
}

impl Observer for Latest {
    const ON: bool = true;

    fn note_with_state(
        &mut self,
        at: Micros,
        device: DeviceId,
        decision: Decision,
        engine: &Engine,
    ) {
        self.note(at, device, decision);
        match decision {
            Decision::Joins { .. } => {
                // The engine has picked the chord, but has yet to cancel
                // the one-shot modifiers on its member keys.
                self.joining = Some(active_chords(engine, device));
            }
            Decision::Matched { rule } => {
                self.choice = self.input.and_then(|key| choice(engine, device, key));
                let chords = self
                    .joining
                    .take()
                    .unwrap_or_else(|| active_chords(engine, device));
                let action = block(engine, device)
                    .and_then(|b| b.rule(rule))
                    .map(|r| &r.action);
                if let (Some(Action::TapHold { .. } | Action::Once { .. }), Some(entry)) =
                    (action, &self.choice)
                {
                    self.pending.insert(rule, (entry.clone(), chords.clone()));
                }
                self.active_chords = Some(chords);
            }
            Decision::PassedThrough { key } if self.input.is_some() => {
                self.choice = choice(engine, device, key);
                self.active_chords = Some(active_chords(engine, device));
            }
            Decision::NotLatched { .. } => {
                if let Some(rule) = self.released {
                    self.pending.remove(&rule);
                }
            }
            _ => {}
        }
    }

    fn note(&mut self, _: Micros, _: DeviceId, decision: Decision) {
        use Decision::*;
        let (key, rule, outcome) = match decision {
            Input { key, press, .. } => {
                self.input = press.then_some(key);
                return;
            }
            Alone { key, .. } | Chord { key } => {
                self.input = Some(key);
                return;
            }
            Matched { rule } => (self.input, Some(rule), None),
            PassedThrough { key } if self.input.is_some() => (Some(key), None, None),
            Gathers { key, .. }
            | Waits {
                key, press: true, ..
            } => (Some(key), None, Some("waiting")),
            Decided {
                key, rule, outcome, ..
            } => {
                let result = match outcome {
                    Outcome::Tap => "tap",
                    Outcome::Hold => "hold",
                    Outcome::Nothing => "nothing",
                };
                (Some(key), Some(rule), Some(result))
            }
            ReleasedAsPressed { key, rule } => {
                self.released = rule;
                self.input = Some(key);
                return;
            }
            Latched { .. } => (self.input, self.released, Some("latched")),
            Unlatched { key, ended, .. } => {
                let origin = self.latched.remove(&key);
                if ended != Ended::TimeUp {
                    if let Some(rule) = origin {
                        self.pending.remove(&rule);
                    }
                    return;
                }
                (Some(key), origin, Some("expired"))
            }
            _ => return,
        };
        self.key = key;
        self.rule = rule;
        self.outcome = outcome;
        let pending = if let (Some(key), Some(id), Some("latched")) = (key, rule, outcome) {
            self.latched.insert(key, id);
            self.pending.get(&id).cloned()
        } else {
            rule.and_then(|id| self.pending.remove(&id))
        };
        (self.choice, self.active_chords) = pending.unzip();
    }
}

#[cfg(test)]
mod tests;
