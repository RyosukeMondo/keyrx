//! The two engines send the same keys, for the shipped layouts and for
//! made-up ones. `keyrx-migrate fuzz` does the same for much longer.
#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::sync::Arc;

use keyrx_core::config::{
    BaseKeyMapping as Old, Condition, DeviceConfig, DeviceIdentifier, KeyCode, KeyMapping,
};
use keyrx_migrate::random::{config, Random};
use keyrx_migrate::{check::check, convert, load};

#[test]
fn shipped_layouts() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut seen = 0;
    for entry in std::fs::read_dir(examples).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "rhai") {
            let old = load(&path).unwrap();
            let text = keyrx_config::write(&convert(&old).keymap).unwrap();
            let new = Arc::new(keyrx_config::parse(&text).unwrap());
            let report = check(&old, &new, 7, 40_000);
            assert!(report.differences.is_empty(), "{path:?} {report:?}");
            assert!(report.events > 1_000, "{path:?}");
            seen += 1;
        }
    }
    assert!(seen >= 9);
}

#[test]
fn made_up_layouts() {
    let (mut streams, mut whole) = (0, 0);
    for seed in 0..300 {
        let old = config(&mut Random(seed));
        let text = keyrx_config::write(&convert(&old).keymap).unwrap();
        let new = Arc::new(keyrx_config::parse(&text).unwrap());
        let report = check(&old, &new, seed << 16, 4_000);
        assert!(report.differences.is_empty(), "seed {seed} {report:?}");
        streams += report.streams;
        whole += report.whole;
    }
    assert!(
        whole * 1000 > streams * 999,
        "{whole} of {streams} to the end"
    );
}

#[test]
fn a_mistake_in_any_rule_is_noticed() {
    let simple = |from, to| Old::Simple { from, to };
    let device = |pattern: &str, to| DeviceConfig {
        identifier: DeviceIdentifier {
            pattern: pattern.into(),
        },
        mappings: vec![KeyMapping::Base(simple(KeyCode::A, to))],
    };
    let config = |numpad, korean, last| {
        let mut config = config(&mut Random(1));
        let mut any = device("*", last);
        for (condition, to) in [
            (Condition::DeviceMatches("*numpad*".into()), numpad),
            (Condition::InputLanguage("ko".into()), korean),
        ] {
            any.mappings.push(KeyMapping::Conditional {
                condition,
                mappings: vec![simple(KeyCode::A, to)],
            });
        }
        let named = ["one*", "two*", "three*", "four*"].map(|p| device(p, KeyCode::B));
        config.devices = named.into_iter().chain([any]).collect();
        config
    };
    use KeyCode::{Escape, Tab, X};
    let old = config(X, X, X);
    let differs = |new| {
        let report = check(&old, &Arc::new(convert(&new).keymap), 3, 40_000);
        !report.differences.is_empty()
    };
    assert!(!differs(config(X, X, X)));
    assert!(differs(config(Tab, X, X)), "a rule for one keyboard");
    assert!(differs(config(X, Escape, X)), "a rule for one language");
    assert!(differs(config(X, X, Tab)), "the fifth block");
}
