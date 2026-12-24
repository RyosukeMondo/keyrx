//! Two keyboards with rules, typed on by hand.
#![allow(clippy::unwrap_used, clippy::panic, dead_code)]

use std::sync::Arc;

use keyrx_config::parse;
use keyrx_engine::{DeviceId, Emit, Engine, Key, Micros, Silent};

pub struct Keyboard {
    pub engine: Engine,
    pub sent: Vec<Emit>,
}

pub fn keyboard(rules: &str) -> Keyboard {
    let text = format!("version = 1\n[[keyboard]]\nmatch = \"*\"\n[keyboard.keys]\n{rules}");
    let keymap = parse(&text).unwrap_or_else(|p| panic!("{p:?}\n{text}"));
    let mut engine = Engine::new(Arc::new(keymap));
    engine.attach(vec!["one".into()]);
    engine.attach(vec!["two".into()]);
    Keyboard {
        engine,
        sent: Vec::new(),
    }
}

impl Keyboard {
    pub fn on(&mut self, device: u16, at: Micros, key: &str, press: bool) {
        let key = Key::from_name(key).unwrap();
        let sent = &mut self.sent;
        self.engine
            .key(at, DeviceId(device), key, press, sent, &mut Silent);
    }

    /// `"0 +A, 50 -A"`: milliseconds, then down or up. Returns what was sent.
    pub fn types(&mut self, keys: &str) -> String {
        for event in keys.split(", ") {
            let (ms, key) = event.split_once(' ').unwrap();
            let at = ms.parse::<Micros>().unwrap() * 1000;
            self.on(0, at, key.get(1..).unwrap(), key.starts_with('+'));
        }
        self.sent()
    }

    pub fn sent(&mut self) -> String {
        let one = |e: Emit| {
            format!(
                "{}{}",
                if e.press { '+' } else { '-' },
                e.key.name().unwrap()
            )
        };
        let all: Vec<_> = self.sent.drain(..).map(one).collect();
        all.join(" ")
    }
}

pub const NAV: &str = "\n[[keyboard.when]]\nlayer = \"nav\"\n[keyboard.when.keys]\nH = \"Left\"\n";
