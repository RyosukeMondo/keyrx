//! Same fixtures as the isolated Linux uinput test. Never install a native hook.
#![allow(clippy::unwrap_used, clippy::panic)]
mod common;
#[path = "../../host/tests/fixtures/daily.rs"]
mod daily;
use common::Bench;
use keyrx_host::orders::Order;

#[test]
fn daily_output_and_release() {
    replay(daily::PROFILE, daily::CASES);
}

#[test]
fn modifier_exchange() {
    replay(daily::EXCHANGE_PROFILE, daily::EXCHANGES);
}

fn replay(profile: &str, cases: &[daily::Case]) {
    let mut b = Bench::with_text(profile);
    let mut failures = Vec::new();
    for case in cases {
        for word in case.input.split_whitespace() {
            let (op, arg) = word.split_at(1);
            match (op, arg) {
                ("+" | "=", key) => b.key(key, true),
                ("-", key) => b.key(key, false),
                ("@", ms) => b.pass(ms.parse::<u64>().unwrap() * 1000),
                ("!", "pause") => b.order(Order::Pause),
                ("!", "resume") => b.order(Order::Resume),
                _ => panic!("unknown action {word}"),
            }
        }
        b.pass(250_000);
        let got = b.typed();
        let empty =
            b.pc.held().is_empty() && b.board.held().is_empty() && b.status().layers_on.is_empty();
        println!(
            "\nCASE {} {empty} [{got}] linux=[{}]",
            case.name, case.linux
        );
        if !empty || got != case.windows {
            failures.push((case.name, got, case.windows, empty));
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}
