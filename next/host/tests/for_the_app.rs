//! What the app asks on the socket: ids of rules, news, plain keys.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

#[path = "common/running.rs"]
mod running;

use std::time::Duration;

use keyrx_host::load::{Loader, ProfileFiles};
use keyrx_host::protocol::{Answer, Ask, Body, FaultKind, Mode};
use running::{keys, rules, Running};

#[test]
fn ids_of_rules_are_the_same_everywhere() {
    let mut r = Running::new();
    assert_eq!(r.fault(Ask::Rules).kind, FaultKind::NoProfile);
    let first = "[[keyboard]]\nmatch = \"other\"\n[keyboard.keys]\nQ = \"Z\"\n";
    let text = rules(
        "A = \"B\"\nSpace = { tap = \"Space\", hold_layer = \"nav\", after = 200 }\n\
         [[keyboard.when]]\nlayer = \"nav\"\n[keyboard.when.keys]\nA = \"Left\"",
    );
    r.profile(
        "p.toml",
        &text.replace("[[keyboard]]", &format!("{first}[[keyboard]]")),
    );
    r.keep("p");
    let Answer::Rules {
        fingerprint,
        layers,
        text,
        blocks,
    } = r.ok(Ask::Rules)
    else {
        panic!("no rules");
    };
    assert_eq!(layers, ["nav"]);
    let patterns: Vec<_> = blocks.iter().map(|b| b.pattern.as_str()).collect();
    assert_eq!(patterns, ["other", "*"]);
    // The text means the same, with the same ids.
    let again = ProfileFiles::in_this_process().read_plain(&text).unwrap();
    assert_eq!(again.fingerprint, fingerprint);
    for (block, of_text) in blocks.iter().zip(&again.keymap.blocks) {
        let names = |rule: &keyrx_engine::Rule| -> Vec<_> {
            rule.keys().map(|k| k.name().unwrap().to_owned()).collect()
        };
        let of_text: Vec<_> = of_text.rules().iter().map(names).collect();
        let keys: Vec<_> = block.rules.iter().map(|r| r.keys.clone()).collect();
        assert_eq!(keys, of_text);
    }
    assert_eq!(r.status().running.unwrap().fingerprint, fingerprint);

    r.record();
    r.press("Space", true);
    std::thread::sleep(Duration::from_millis(250));
    r.tap("A");
    r.press("Space", false);
    let (all_keys, japanese) = (true, true);
    let Answer::Why {
        cards,
        places,
        rules,
        facts,
        fingerprint: of_why,
        ..
    } = r.ok(Ask::Why { all_keys, japanese })
    else {
        panic!("no why");
    };
    assert_eq!((of_why, cards.len()), (fingerprint, 2));
    for (at, key) in ["Space", "A"].into_iter().enumerate() {
        let id = rules[at].unwrap();
        let rule = &blocks[id.block].rules[id.rule as usize];
        assert_eq!((id.block, rule.keys[0].as_str()), (1, key));
        assert_eq!(rule.place, places[at]);
        let matched = facts[at].iter().find(|f| f["what"] == "matched").unwrap();
        assert_eq!(matched["rule"], serde_json::to_value(id).unwrap());
    }
    let what = |at: usize| -> Vec<_> {
        let words = facts[at].iter().map(|f| f["what"].as_str().unwrap());
        words.collect()
    };
    assert_eq!(
        what(0),
        [
            "input",
            "matched",
            "decided",
            "layer",
            "input",
            "released_as_pressed",
            "layer"
        ]
    );
    assert_eq!(facts[0][2]["outcome"], "hold");
    assert_eq!(facts[0][2]["why"], "time_up");
    assert_eq!(facts[0][3]["layer"], "nav");
    assert!(what(1).ends_with(&["sent"]));
}

#[test]
fn a_program_too_many_is_told_so() {
    let mut r = Running::new();
    let mut others: Vec<_> = (0..7).map(|_| r.other_client()).collect();
    assert_eq!(r.status().mode, Mode::NoProfile);
    for other in &mut others {
        other.ask(Ask::Status).unwrap();
    }
    let refused = |r: &Running| {
        let hear = r.other_client().hear(Some(Duration::from_secs(1)));
        match hear.map(|r| r.body) {
            Ok(Body::Error(fault)) => fault.kind == FaultKind::Busy,
            _ => false,
        }
    };
    assert!(refused(&r));
    drop(others.pop());
    std::thread::sleep(Duration::from_millis(100));
    r.other_client().ask(Ask::Status).unwrap();
}

#[test]
fn what_a_connection_began_ends_with_it() {
    let mut r = Running::new();
    r.profile("p.toml", &rules(r#"A = "B""#));
    r.keep("p");
    let app = |name: &str| Ask::SetApp {
        names: vec![name.to_owned()],
    };
    let mut other = r.other_client();
    for ask in [app("editor"), Ask::PlainKeys { on: true }] {
        assert_eq!(other.ask(ask).unwrap().body, Body::Ok(Answer::Done));
    }
    assert_eq!(r.tap("A"), keys(&["A"]), "plain as soon as it is answered");
    assert_eq!(r.fault(app("game")).kind, FaultKind::Busy);
    let Body::Ok(Answer::News { status }) = r.client.ask(Ask::News).unwrap().body else {
        panic!("no news");
    };
    assert_eq!(status.mode, Mode::PlainKeys);
    drop(other);
    let Answer::News { status } = r.hear() else {
        panic!("no news");
    };
    assert_eq!(
        (status.mode, status.running.is_some()),
        (Mode::Remapping, true)
    );
    // That it is held again is the next news, or the same.
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(r.tap("A"), keys(&["B"]));
    let mut other = r.other_client();
    assert_eq!(other.ask(app("game")).unwrap().body, Body::Ok(Answer::Done));
}
