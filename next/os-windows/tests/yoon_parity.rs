//! The synthetic Windows hook and a simulated input method notification.
#![allow(clippy::unwrap_used, clippy::panic)]
mod common;
#[path = "../../host/tests/fixtures/yoon.rs"]
mod yoon;
use common::{place, Bench};

#[test]
fn yoon_output() {
    let mut b = Bench::with_text(yoon::PROFILE);
    b.pc.japanese();
    let mut wrong = vec![];
    for &(name, steps, expected) in yoon::CASES {
        for word in steps.split_whitespace() {
            match word.split_at(1) {
                ("+", key) => b.key(key, true),
                ("-", key) => b.key(key, false),
                (">", key) => b.pc.key(place(key), true),
                (":", app) => yoon::focus(app, |o| b.order(o)),
                _ if matches!(word, "on" | "off") => b.order(yoon::ime(word == "on")),
                _ => panic!("{word}"),
            }
        }
        let got = b.typed();
        let clear =
            b.pc.held().is_empty() && b.board.held().is_empty() && b.status().layers_on.is_empty();
        println!("\nYOON {name} {clear} [{got}]");
        if !clear || got != expected {
            wrong.push((name, got, expected));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}
