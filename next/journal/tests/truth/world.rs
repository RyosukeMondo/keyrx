//! What really happened.

use std::sync::Arc;

use keyrx_engine::{Emit, Engine, Key, Keymap, LayerId, Rule, Silent, Term};
use keyrx_journal::{Card, Event, Recording, What};
use proptest::prelude::*;
use serde_json::Value;

/// A finger on a key.
#[derive(Clone, Debug)]
pub struct Press {
    pub keyboard: u16,
    pub key: Key,
    /// 0 for a key that was down before the start.
    pub down: u64,
    pub up: Option<u64>,
    pub repeats: usize,
    /// Its place in the list of events; 0 if before the start.
    pub nth: usize,
}

impl Press {
    pub fn name(&self) -> &'static str {
        self.key.name().unwrap()
    }

    pub fn is_down(&self, at: u64) -> bool {
        self.down <= at && self.up.is_none_or(|up| up >= at)
    }
}

/// How things were after one call of the engine.
struct State {
    at: u64,
    layers: Vec<LayerId>,
    held: Vec<Key>,
    ime: bool,
    /// `None`: nobody knew what was in front.
    mail: Option<bool>,
}

pub struct World<'a> {
    pub keymap: &'a Keymap,
    pub presses: Vec<Press>,
    /// Keys that were down before the start.
    pub before: Vec<Press>,
    /// When each keyboard was unplugged.
    pub unplugged: Vec<(u64, u16)>,
    states: Vec<State>,
    sent: Vec<(u64, Emit)>,
}

impl<'a> World<'a> {
    pub fn new(recording: &Recording, keymap: &'a Arc<Keymap>, now: u64) -> Self {
        let mut world = Self {
            keymap,
            presses: Vec::new(),
            before: Vec::new(),
            unplugged: Vec::new(),
            states: Vec::new(),
            sent: Vec::new(),
        };
        for (nth, event) in (1..).zip(&recording.events) {
            world.see(nth, event);
        }
        world.run(recording, keymap, now);
        world
    }

    fn see(&mut self, nth: usize, event: &Event) {
        let at = event.at;
        let (keyboard, key, press) = match event.what {
            What::Key {
                keyboard,
                key,
                press,
            } => (keyboard, key, press),
            What::Unplugged { keyboard } => {
                self.unplugged.push((at, keyboard));
                return;
            }
            _ => return,
        };
        let open = |p: &&mut Press| (p.keyboard, p.key, p.up) == (keyboard, key, None);
        let new = Press {
            keyboard,
            key,
            down: at,
            up: None,
            repeats: 0,
            nth,
        };
        match (self.presses.iter_mut().rev().find(open), press) {
            (Some(open), true) => open.repeats += 1,
            (Some(open), false) => open.up = Some(at),
            (None, true) => self.presses.push(new),
            (None, false) => self.before.push(Press {
                down: 0,
                up: Some(at),
                nth: 0,
                ..new
            }),
        }
    }

    /// The same typing without anybody watching the engine.
    fn run(&mut self, recording: &Recording, keymap: &Arc<Keymap>, now: u64) {
        let mut engine = recording.engine(keymap);
        self.note(0, &engine, Vec::new());
        for event in &recording.events {
            self.wait(&mut engine, event.at);
            let mut out = Vec::new();
            event.apply(&mut engine, &mut out, &mut Silent);
            if let What::Unplugged { keyboard } = event.what {
                let gone = |p: &&mut Press| p.keyboard == keyboard && p.up.is_none();
                self.presses.iter_mut().filter(gone).for_each(|p| {
                    // Only what the engine had begun to handle is let go.
                    if p.down <= event.at {
                        p.up = Some(event.at)
                    }
                });
            }
            self.note(event.at, &engine, out);
        }
        self.wait(&mut engine, now);
    }

    fn wait(&mut self, engine: &mut Engine, until: u64) {
        while let Some(due) = engine.next_deadline().filter(|&due| due <= until) {
            let mut out = Vec::new();
            engine.advance(due, &mut out, &mut Silent);
            self.note(due, engine, out);
        }
    }

    fn note(&mut self, at: u64, engine: &Engine, sent: Vec<Emit>) {
        self.states.push(State {
            at,
            layers: engine.layers_on().collect(),
            held: engine.held().collect(),
            ime: engine.ime().0,
            mail: engine.app().map(|names| !names.is_empty()),
        });
        self.sent.extend(sent.into_iter().map(|emit| (at, emit)));
    }

    /// Whether it was so at `at`: just before or some time in that moment.
    fn was(&self, at: u64, so: impl Fn(&State) -> bool) -> bool {
        let before = self.states.iter().rfind(|s| s.at < at);
        let then = self.states.iter().filter(|s| s.at == at);
        then.chain(before).any(so)
    }

    pub fn layer(&self, name: &str) -> LayerId {
        let at = self.keymap.layers.iter().position(|l| l == name).unwrap();
        LayerId(u16::try_from(at).unwrap())
    }

    /// The layer may go on and off within the moment, so several keys handled in
    /// one call can only be checked from outside for the end of it.
    pub fn layer_was(&self, at: u64, name: &str, on: bool) -> bool {
        let id = self.layer(name);
        self.was(at, |s| s.layers.contains(&id) == on)
    }

    pub fn was_held(&self, at: u64, name: &str) -> bool {
        self.was(at, |s| s.held.iter().any(|k| k.name() == Some(name)))
    }

    /// Whether `but`, such as `layer_off nav`, was so at `at` and is the
    /// opposite of a condition of `rule`.
    pub fn condition_failed(&self, rule: &Rule, but: &str, at: Option<u64>, board: u16) -> bool {
        let (what, of) = but.split_once(' ').unwrap_or((but, ""));
        let then = |so: &dyn Fn(&State) -> bool| at.is_none_or(|at| self.was(at, so));
        let asked = |term: Term| rule.when.contains(&term);
        match what {
            "layer_on" => asked(Term::Layer(self.layer(of), false)),
            "layer_off" => asked(Term::Layer(self.layer(of), true)),
            "ime_on" => asked(Term::Ime(false)) && then(&|s| s.ime),
            "ime_off" => asked(Term::Ime(true)) && then(&|s| !s.ime),
            "app_is" => asked(Term::App(vec![of.into()], false)) && then(&|s| s.mail == Some(true)),
            "app_is_not" => {
                asked(Term::App(vec![of.into()], true)) && then(&|s| s.mail == Some(false))
            }
            "app_unknown" => {
                let asks = rule.when.iter().any(|t| matches!(t, Term::App(..)));
                asks && then(&|s| s.mail.is_none())
            }
            "board_is_not" => asked(Term::Device(of.into())) && board == 1,
            _ => false,
        }
    }

    pub fn rule(&self, line: usize) -> &Rule {
        &self.keymap.blocks[0].rules()[line - 1]
    }

    /// Everything that went down is on one card.
    pub fn sent_is_told(&self, cards: &[Card]) -> Result<(), TestCaseError> {
        let downs = self.sent.iter().filter(|(_, e)| e.press);
        let mut sent: Vec<_> = downs
            .map(|(_, e)| e.key.name().unwrap().to_owned())
            .collect();
        let mut told: Vec<_> = cards.iter().flat_map(|c| c.sent.clone()).collect();
        sent.sort_unstable();
        told.sort_unstable();
        prop_assert_eq!(sent, told);
        Ok(())
    }

    /// Something was sent at `at`.
    pub fn sent_at(&self, at: u64, name: &str, press: bool) -> bool {
        let same = |(t, e): &(u64, Emit)| (*t, e.key.name(), e.press) == (at, Some(name), press);
        self.sent.iter().any(same)
    }

    /// `n` puts the facts of all keys in one order, and what they say was sent
    /// is what was sent. Only releases of keys that nobody saw going down are on
    /// no card.
    pub fn facts_are_in_order(&self, facts: &[Vec<Value>]) -> Result<(), TestCaseError> {
        prop_assert_eq!(facts.len(), self.presses.len());
        for of_one in facts {
            prop_assert!(of_one.is_sorted_by_key(|f| f["n"].as_u64()));
        }
        let mut all: Vec<&Value> = facts.iter().flatten().collect();
        all.sort_by_key(|f| f["n"].as_u64());
        prop_assert!(all.is_sorted_by_key(|f| f["at"].as_u64()));
        let mut sent = self.sent.iter();
        for fact in all.iter().filter(|f| f["what"] == "sent") {
            let this = (
                fact["at"].as_u64(),
                fact["key"].as_str(),
                fact["press"].as_bool(),
            );
            let found = sent.any(|(at, e)| (Some(*at), e.key.name(), Some(e.press)) == this);
            prop_assert!(found, "not in this order: {:?}", fact);
        }
        Ok(())
    }
}
