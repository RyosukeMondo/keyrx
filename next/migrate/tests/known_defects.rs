//! The defects in `known.rs`, shown on the old engine alone, next to what the
//! new one does with the same keys.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use std::sync::Arc;

use keyrx_core::config::{
    BaseKeyMapping as Old, Condition, ConditionItem, ConfigRoot, DeviceConfig, DeviceIdentifier,
    KeyCode, KeyMapping, Metadata, Version,
};
use keyrx_core::runtime::{KeyEvent, Remapper};
use keyrx_engine::{Engine, Silent};
use keyrx_migrate::{check::check, convert};

use KeyCode::{CapsLock, Escape, LCtrl, LShift, Tab, A, B, X};

type Sent = Vec<(KeyCode, bool)>;

fn config(mappings: Vec<KeyMapping>) -> ConfigRoot {
    ConfigRoot {
        version: Version::current(),
        devices: vec![DeviceConfig {
            identifier: DeviceIdentifier {
                pattern: "*".into(),
            },
            mappings,
        }],
        metadata: Metadata {
            compilation_timestamp: 0,
            compiler_version: String::new(),
            source_hash: String::new(),
        },
    }
}

fn on_layer(id: u8, mapping: Old) -> KeyMapping {
    KeyMapping::conditional(Condition::ModifierActive(id), vec![mapping])
}

/// Sends `(ms, key, press)` and returns what each engine sent.
fn both(config: &ConfigRoot, keys: &[(u64, KeyCode, bool)]) -> (Sent, Sent, Vec<u8>, usize) {
    let mut old = Remapper::from_blocks(&config.devices);
    let mut new = Engine::new(Arc::new(convert(config).keymap));
    let device = new.attach(vec!["keyboard".into()]);
    let (mut from_old, mut from_new) = (Vec::new(), Vec::new());
    for &(ms, key, press) in keys {
        let at = ms * 1000;
        from_old.extend(old.tick(at));
        let event = if press {
            KeyEvent::press(key)
        } else {
            KeyEvent::release(key)
        };
        let done = old.process(event.with_timestamp(at), |_| Vec::new(), None);
        from_old.extend(done.outputs);
        let key = keyrx_engine::Key(key as u16);
        new.key(at, device, key, press, &mut from_new, &mut Silent);
    }
    let old_sent = from_old.iter().map(|e| (e.keycode(), e.is_press()));
    let new_sent = from_new.iter().map(|e| {
        let name = e.key.name().expect("a real key");
        let key = keyrx_core::parser::validators::parse_physical_key(name).unwrap();
        (key, e.press)
    });
    let layers = new.layers_on().count();
    (
        old_sent.collect(),
        new_sent.collect(),
        old.active_modifiers(),
        layers,
    )
}

#[test]
fn a_key_keeps_the_tap_hold_settings_it_used_first() {
    // CapsLock is Escape/Ctrl, but on layer 0 it is B/Shift.
    let config = config(vec![
        KeyMapping::Base(Old::TapHoldKey {
            from: CapsLock,
            tap: Some(Escape),
            hold: LCtrl,
            threshold_ms: 200,
        }),
        KeyMapping::Base(Old::Modifier {
            from: Tab,
            modifier_id: 0,
        }),
        on_layer(
            0,
            Old::TapHoldKey {
                from: CapsLock,
                tap: Some(B),
                hold: LShift,
                threshold_ms: 200,
            },
        ),
    ]);
    let keys = [
        (0, CapsLock, true),
        (50, CapsLock, false),
        (100, Tab, true),
        (150, CapsLock, true),
        (200, CapsLock, false),
    ];
    let (old, new, ..) = both(&config, &keys);
    assert_eq!(old[2..], [(Escape, true), (Escape, false)], "wrong: not B");
    assert_eq!(new[2..], [(B, true), (B, false)]);
}

#[test]
fn a_layer_stays_on_when_its_key_means_something_else_at_release() {
    // A switches on layer 0; on layer 1 (Tab) A is X.
    let config = config(vec![
        KeyMapping::Base(Old::Modifier {
            from: A,
            modifier_id: 0,
        }),
        KeyMapping::Base(Old::Modifier {
            from: Tab,
            modifier_id: 1,
        }),
        on_layer(1, Old::Simple { from: A, to: X }),
        on_layer(0, Old::Simple { from: B, to: X }),
    ]);
    let keys = [
        (0, A, true),
        (10, Tab, true),
        (20, A, false),
        (30, Tab, false),
    ];
    let (old, new, old_layers, new_layers) = both(&config, &keys);
    assert_eq!(old, [(X, false)], "wrong: X was never pressed");
    assert_eq!(old_layers, [0], "wrong: no key is down, layer 0 is on");
    assert_eq!(new, []);
    assert_eq!(new_layers, 0);
}

#[test]
fn a_latched_modifier_is_forgotten() {
    // Tap A: one-shot Shift. On layer 0 (toggled... held by Tab) A is a layer key.
    let config = config(vec![
        KeyMapping::Base(Old::OneShot {
            from: A,
            modifier: LShift,
            timeout_ms: 0,
        }),
        KeyMapping::Base(Old::Modifier {
            from: Tab,
            modifier_id: 0,
        }),
        on_layer(
            0,
            Old::Modifier {
                from: A,
                modifier_id: 1,
            },
        ),
    ]);
    let keys = [
        (0, A, true),
        (10, A, false),
        (20, Tab, true),
        (30, A, true),
        (40, A, false),
        (50, Tab, false),
        (60, B, true),
        (70, B, false),
    ];
    let (old, new, old_layers, new_layers) = both(&config, &keys);
    let shift_up = (LShift, false);
    assert!(!old.contains(&shift_up), "wrong: Shift stays down for good");
    assert_eq!(old_layers, [1], "wrong: layer 1 stays on too");
    assert!(new.contains(&shift_up));
    assert_eq!(new_layers, 0);
}

#[test]
fn a_layer_goes_off_while_a_second_key_still_holds_it() {
    // Tab and CapsLock both hold layer 0, where A is X.
    let config = config(vec![
        KeyMapping::modifier(Tab, 0),
        KeyMapping::modifier(CapsLock, 0),
        on_layer(0, Old::Simple { from: A, to: X }),
    ]);
    let keys = [
        (0, Tab, true),
        (10, CapsLock, true),
        (20, Tab, false),
        (30, A, true),
        (40, A, false),
        (50, CapsLock, false),
    ];
    let (old, new, ..) = both(&config, &keys);
    assert_eq!(old, [(A, true), (A, false)], "wrong: CapsLock is down");
    assert_eq!(new, [(X, true), (X, false)]);
}

#[test]
fn a_key_that_waited_is_judged_by_when_the_wait_ended() {
    // A is B, or Shift after 100 ms. Tab is not decided until A is released.
    let config = config(vec![
        KeyMapping::tap_hold(Tab, Escape, 0, 300),
        KeyMapping::Base(Old::TapHoldKeyTimeoutOnly {
            from: A,
            tap: Some(B),
            hold: LShift,
            threshold_ms: 100,
        }),
    ]);
    let keys = [
        (0, Tab, true),
        (10, A, true),
        (150, X, true),
        (200, A, false),
        (210, X, false),
        (400, Tab, false),
    ];
    let (old, new, ..) = both(&config, &keys);
    // A was down for 140 ms when X was pressed: Shift+X.
    let x = [(X, true), (X, false)];
    let wrong = [&[(LShift, true), (LShift, false)], &x[..]].concat();
    assert_eq!(old, wrong, "wrong: X without Shift");
    assert_eq!(new, [(LShift, true), x[0], (LShift, false), x[1]]);
}

#[test]
fn a_one_shot_applies_to_two_keys_if_the_first_is_a_hold() {
    let one_shot = |modifier| Old::OneShot {
        from: A,
        modifier,
        timeout_ms: 0,
    };
    let mut mappings = vec![
        KeyMapping::Base(one_shot(LShift)),
        KeyMapping::Base(Old::TapHoldKey {
            from: Tab,
            tap: Some(Escape),
            hold: B,
            threshold_ms: 200,
        }),
    ];
    let tap = [(0, A, true), (10, A, false)];
    let then = [(20, Tab, true), (400, Tab, false), (500, X, true)];
    let (old, new, ..) = both(&config(mappings.clone()), &[&tap[..], &then].concat());
    let shift_up = |sent: &Sent| sent.iter().position(|k| *k == (LShift, false));
    let x = |sent: &Sent| sent.iter().position(|k| *k == (X, true));
    assert!(shift_up(&old) > x(&old), "wrong: X gets Shift too, {old:?}");
    assert!(shift_up(&new) < x(&new), "{new:?}");

    // On layer 0 the key is a one-shot Ctrl instead.
    mappings.push(KeyMapping::modifier(CapsLock, 0));
    mappings.push(on_layer(0, one_shot(LCtrl)));
    let then = [(20, CapsLock, true), (30, A, true), (40, A, false)];
    let (old, new, ..) = both(&config(mappings), &[&tap[..], &then].concat());
    assert!(!old.contains(&(LCtrl, true)), "wrong: no Ctrl, {old:?}");
    assert!(new.contains(&(LCtrl, true)), "{new:?}");
}

#[test]
fn a_language_no_system_reports_is_left_out() {
    let on = |condition| KeyMapping::Conditional {
        condition,
        mappings: vec![Old::Simple { from: A, to: X }],
    };
    let tag = || "ja_jp".to_owned();
    let plain = KeyMapping::simple(A, B);
    let never = convert(&config(vec![
        plain.clone(),
        on(Condition::InputLanguage(tag())),
    ]));
    assert_eq!(never.keymap.blocks[0].rules().len(), 1);
    assert_eq!(never.dead.len(), 1);
    let not = Condition::NotActive(vec![ConditionItem::InputLanguage(tag())]);
    let (old, new, ..) = both(&config(vec![plain, on(not)]), &[(0, A, true)]);
    assert_eq!((old, new), (vec![(X, true)], vec![(X, true)]));
}

#[test]
fn a_rule_the_old_engine_never_tried_is_left_out() {
    // "Neither 0 nor 1" is narrower than "not 0", but was tried after it.
    let not = |ids: &[u8], to| KeyMapping::Conditional {
        condition: Condition::NotActive(
            ids.iter()
                .map(|&id| ConditionItem::ModifierActive(id))
                .collect(),
        ),
        mappings: vec![Old::Simple { from: A, to }],
    };
    let config = config(vec![not(&[0], B), not(&[0, 1], X)]);
    let (old, new, ..) = both(&config, &[(0, A, true), (10, A, false)]);
    assert_eq!(old, [(B, true), (B, false)]);
    assert_eq!(new, old);
    assert_eq!(convert(&config).dead.len(), 1);
}

#[test]
fn a_block_for_keyboards_already_taken_is_left_out() {
    let mut config = config(vec![KeyMapping::simple(A, B)]);
    let mut second = config.devices[0].clone();
    second.identifier.pattern = "usb*".into();
    config.devices.push(second);
    let converted = convert(&config);
    assert_eq!(converted.keymap.blocks.len(), 1);
    assert_eq!(converted.dead.len(), 1);
    let text = keyrx_config::write(&converted.keymap).unwrap();
    assert!(keyrx_config::parse(&text).is_ok());
}

#[test]
fn the_comparison_avoids_a_known_defect_and_reports_a_new_one() {
    let same = config(vec![KeyMapping::simple(A, B)]);
    let changed = config(vec![KeyMapping::simple(A, X)]);
    let keymap = |c| Arc::new(convert(c).keymap);
    assert!(check(&same, &keymap(&same), 1, 4_000)
        .differences
        .is_empty());
    assert!(!check(&same, &keymap(&changed), 1, 4_000)
        .differences
        .is_empty());

    let sticky = config(vec![
        KeyMapping::modifier(Tab, 0),
        KeyMapping::tap_hold(A, B, 1, 200),
        on_layer(
            0,
            Old::HoldOnly {
                from: A,
                hold_modifier: 1,
                threshold_ms: 200,
            },
        ),
    ]);
    let report = check(&sticky, &keymap(&sticky), 1, 40_000);
    // It keeps clear of the defect and compares what is left to the end.
    assert!(report.differences.is_empty(), "{report:?}");
    assert!(report.whole * 10 > report.streams * 9, "{report:?}");
}

#[test]
fn a_profile_without_rules_can_be_converted() {
    let mut empty = config(Vec::new());
    empty.devices[0].identifier.pattern = String::new();
    for devices in [empty.devices.clone(), Vec::new()] {
        empty.devices = devices;
        let text = keyrx_config::write(&convert(&empty).keymap).unwrap();
        assert_eq!(keyrx_config::parse(&text).unwrap().blocks[0].pattern, "*");
    }
}
