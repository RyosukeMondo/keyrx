//! What the explanation says about keys pressed together.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod common;

use std::sync::Arc;

use common::*;
use keyrx_engine::Keymap;
use keyrx_journal::{Card, Kind};

fn keymap() -> Arc<Keymap> {
    let text = LAYOUT.replace("Q = \"Quote\"\n", "\"J+K\" = \"Escape\"\n");
    Arc::new(keyrx_config::parse(&text).unwrap())
}

fn steps(card: &Card) -> String {
    let steps = card.steps.iter().map(|s| s.text.as_str());
    steps.collect::<Vec<_>>().join(" ")
}

#[test]
fn each_key_of_a_chord_says_which_rule_did_it() {
    let recording = typed(&[
        (0, "K", true),
        (30, "J", true),
        (90, "K", false),
        (95, "J", false),
    ]);
    let cards = cards(&recording, &keymap());
    assert_eq!(cards[0].sent, ["Escape"]);
    assert_eq!((cards[0].kind, cards[0].line), (Kind::Rule, Some(9)));
    assert!(
        cards[0].because.contains("J+K → Escape"),
        "{}",
        cards[0].because
    );
    assert!(
        cards[1].because.starts_with("Part of a chord with K"),
        "{}",
        cards[1].because
    );
    assert_eq!((cards[1].kind, cards[1].line), (Kind::Rule, Some(9)));
    assert!(cards[1].sent.is_empty());
    let released: Vec<_> = cards.iter().map(|c| c.released).collect();
    assert_eq!(released, [Some(90_000), Some(95_000)]);
}

#[test]
fn a_chord_that_did_not_happen_says_why() {
    let why = |keys: &[(u64, &str, bool)]| {
        let card = cards(&typed(keys), &keymap()).remove(0);
        assert_eq!(card.sent, ["J"]);
        steps(&card)
    };
    let late = why(&[(0, "J", true), (62, "J", false)]);
    assert!(late.contains("waits up to 50 ms"), "{late}");
    assert!(late.contains("not complete within 50 ms: J+K."), "{late}");
    assert!(why(&[(0, "J", true), (20, "J", false)]).contains("J was released before"));
    assert!(
        why(&[(0, "J", true), (20, "L", true)]).contains("no chord here has it together with J.")
    );
    // K waits for L, so it says for whom.
    let text = LAYOUT.replace("Q = \"Quote\"\n", "\"J+K+L\" = \"Escape\"\n");
    let keymap = Arc::new(keyrx_config::parse(&text).unwrap());
    let recording = typed(&[(0, "J", true), (20, "K", true), (400, "K", false)]);
    let other = steps(&cards(&recording, &keymap)[1]);
    assert!(other.contains("J could still begin a chord"), "{other}");
}
