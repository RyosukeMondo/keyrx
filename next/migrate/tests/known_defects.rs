//! The defects in `known.rs`, shown on the old engine alone, next to what the
//! new one does with the same keys.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use std::sync::Arc;

use keyrx_core::config::{
    BaseKeyMapping as Old, Condition, ConfigRoot, DeviceConfig, DeviceIdentifier, KeyCode,
    KeyMapping, Metadata, Version,
};
use keyrx_core::runtime::{KeyEvent, Remapper};
use keyrx_engine::{Engine, Silent};
use keyrx_migrate::{check::check, convert, known::Known};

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
fn the_comparison_names_a_known_defect_and_reports_a_new_one() {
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
    assert!(report.known.contains_key(&Known::FirstTapHoldSticks));
    assert!(report.differences.is_empty());
}
