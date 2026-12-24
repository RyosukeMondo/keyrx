//! Rules for one application.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod common;

use common::*;
use keyrx_config::{check, notes, parse, write, WriteError};
use keyrx_engine::{Action, Block, Key, Keymap, Micros, Rule, Silent, Term};

fn when(app: &str, keys: &str) -> String {
    format!("[[keyboard.when]]\napp = {app}\n[keyboard.when.keys]\n{keys}\n")
}

impl Keyboard {
    fn app(&mut self, ms: Micros, names: &[&str]) {
        let names: Vec<String> = names.iter().map(|&n| n.into()).collect();
        let sent = &mut self.sent;
        self.engine.set_app(ms * 1000, &names, sent, &mut Silent);
    }
}

#[test]
fn a_rule_is_for_the_application_in_front() {
    let mut k = keyboard(&when(
        "[\"firefox*\", \"Chromium\", \"!*private*\"]",
        "J = \"Down\"",
    ));
    for (names, sent) in [
        (&[][..], "+J -J"),
        (&["mail"], "+J -J"),
        (&["Firefox ESR", "News"], "+Down -Down"),
        (&["chromium"], "+Down -Down"),
        (&["chromium", "Private window"], "+J -J"),
    ] {
        k.app(0, names);
        assert_eq!(k.types("0 +J, 0 -J"), sent, "{names:?}");
    }
    let mut k = keyboard(&when("\"!game\"", "J = \"Down\""));
    assert_eq!(
        k.types("0 +J, 0 -J"),
        "+Down -Down",
        "unknown is not a game"
    );
    k.app(1, &["game"]);
    assert_eq!(k.types("1 +J, 1 -J"), "+J -J");
}

#[test]
fn a_key_that_is_down_keeps_what_it_does() {
    let mut k = keyboard(&when("\"game\"", "J = \"Down\"\nK = { layer = \"nav\" }"));
    k.app(0, &["game"]);
    assert_eq!(k.types("0 +J, 1 +K"), "+Down");
    k.app(5, &["mail"]);
    assert_eq!(k.engine.layers_on().count(), 1);
    assert_eq!(k.types("9 -J, 9 -K, 10 +J"), "-Down +J");
    assert_eq!(k.engine.layers_on().count(), 0);
    k.app(12, &["game"]);
    assert_eq!(k.types("15 -J"), "-J");
}

#[test]
fn a_key_that_waits_gets_the_rules_of_where_it_arrives() {
    let space = "Space = { tap = \"Space\", hold = \"LCtrl\" }\n";
    let mut k = keyboard(&format!("{space}{}", when("\"game\"", "J = \"Down\"")));
    k.types("0 +Space, 10 +J");
    k.app(20, &["game"]);
    assert_eq!(k.types("30 -Space, 40 -J"), "+Space -Space +Down -Down");
    // What was due before the change happened before it.
    let mut k = keyboard(&format!("{space}{}", when("\"game\"", "J = \"Down\"")));
    k.types("0 +Space, 10 +J");
    k.app(300, &["game"]);
    assert_eq!(k.sent(), "+LCtrl +J");
}

#[test]
fn conditions_that_exclude_each_other_are_noted() {
    let note = |app| {
        let keys = when(app, "J = \"Down\"");
        let text = format!("version = 1\n[[keyboard]]\n{keys}");
        notes(&parse(&text).unwrap()).len()
    };
    assert_eq!(note("[\"Fire*\", \"!fire*\"]"), 1);
    assert_eq!(note("[\"firefox\", \"files\", \"!f*\"]"), 1);
    assert_eq!(note("[\"firefox\", \"mail\", \"!f*\"]"), 0);
    assert_eq!(note("[\"f*\", \"!firefox\"]"), 0);
}

fn keymap(rules: Vec<Vec<Term>>) -> Keymap {
    let rule = |(line, when)| Rule {
        key: Key::from_name("J").unwrap(),
        with: Vec::new(),
        when,
        action: Action::Keys(vec![Key(1)]),
        line,
    };
    let rules = (1..).zip(rules).map(rule).collect();
    Keymap {
        blocks: vec![Block::new("*".into(), rules)],
        layers: Vec::new(),
    }
}

fn app(names: &[&str], is: bool) -> Term {
    Term::App(names.iter().map(|&n| n.into()).collect(), is)
}

#[test]
fn the_same_applications_in_another_order_are_the_same_case() {
    let twice = keymap(vec![
        vec![app(&["a", "b"], true)],
        vec![app(&["B", "a"], true)],
    ]);
    assert_eq!(check(&twice).len(), 1);
    let other = keymap(vec![vec![app(&["a", "b"], true)], vec![app(&["a"], true)]]);
    assert_eq!(check(&other).len(), 0);
}

#[test]
fn what_a_file_cannot_say_is_refused() {
    for terms in [
        vec![app(&["a"], true), app(&["b"], true)],
        vec![app(&[], true)],
        vec![app(&["!a"], true)],
        vec![app(&[""], false)],
    ] {
        assert_eq!(write(&keymap(vec![terms])), Err(WriteError::Apps));
    }
    let fine = keymap(vec![vec![app(&["a"], true), app(&["b", "!c"], false)]]);
    let read = parse(&write(&fine).unwrap()).unwrap();
    let when = |k: &Keymap| k.blocks[0].rules()[0].when.clone();
    assert_eq!(when(&read), when(&fine));
}
