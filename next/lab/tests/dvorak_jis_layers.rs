//! `examples/dvorak_jis_layers.toml` types what the table beside this file says.
//! The table was not made with keyrx: it says what the program did that this
//! file replaces, so it finds a mistake in the file and one in the engine.
//!
//! A line is `+B +W -W -B = Ctrl+W`: what is pressed and released, then the keys
//! a program gets, each with the modifiers that are down. `alone` is a modifier
//! that was tapped; `ime` in front switches the input method on.
#![allow(clippy::expect_used)]

use std::path::Path;
use std::sync::Arc;

use keyrx_engine::{Emit, Engine, Key, Keymap, Silent};

fn typed(keymap: &Arc<Keymap>, case: &str) -> Vec<Emit> {
    let mut engine = Engine::new(Arc::clone(keymap));
    let keyboard = engine.attach(vec!["any".into()]);
    let mut out = Vec::new();
    for (at, word) in (1..).zip(case.split_whitespace()) {
        let at = at * 10_000;
        if word == "ime" {
            engine.set_ime(at, true, "ja", &mut out, &mut Silent);
        } else {
            let (sign, name) = word.split_at(1);
            let key = Key::from_name(name).expect("a key");
            engine.key(at, keyboard, key, sign == "+", &mut out, &mut Silent);
        }
    }
    out
}

/// What a program makes of it.
fn read(sent: &[Emit]) -> String {
    let (mut down, mut keys, mut alone) = (Vec::new(), Vec::new(), Vec::new());
    for emit in sent {
        let name = emit.key.name().expect("a name");
        match (emit.key.is_modifier(), emit.press) {
            (true, true) => {
                down.push(name);
                alone.push(format!("{name} alone"));
            }
            (true, false) => down.retain(|d| *d != name),
            (false, true) => {
                let mut with: Vec<&str> = down.iter().filter_map(|d| d.get(1..)).collect();
                with.sort_unstable();
                with.dedup();
                let with = with.join("+");
                keys.push(if with.is_empty() {
                    name.into()
                } else {
                    format!("{with}+{name}")
                });
            }
            (false, false) => {}
        }
    }
    assert!(down.is_empty(), "left down: {down:?}");
    match (keys.is_empty(), alone.is_empty()) {
        (false, _) => keys.join(" "),
        (true, false) => alone.join(" "),
        (true, true) => "-".into(),
    }
}

#[test]
fn the_layout_types_what_the_table_says() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let config = root.join("../../examples/dvorak_jis_layers.toml");
    let keymap = Arc::new(
        keyrx_profile::load(&config)
            .expect("a configuration")
            .keymap,
    );
    let rows = include_str!("dvorak_jis_layers.txt").lines();
    let rows = rows.filter(|l| !l.is_empty() && !l.starts_with('#'));
    let mut wrong = Vec::new();
    let mut all = 0;
    for row in rows {
        let (case, want) = row.split_once(" = ").expect("a case and what it types");
        let got = read(&typed(&keymap, case));
        all += 1;
        if got != want {
            wrong.push(format!("{case}: {got}, not {want}"));
        }
    }
    assert!(all > 1000, "only {all} rows");
    assert!(
        wrong.is_empty(),
        "{} of {all}:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}
