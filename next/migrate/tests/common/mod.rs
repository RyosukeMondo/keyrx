//! The same keys for both engines.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use keyrx_core::config::{
    BaseKeyMapping as Old, Condition, ConfigRoot, DeviceConfig, DeviceIdentifier, KeyCode,
    KeyMapping, Metadata, Version,
};
use keyrx_core::runtime::{KeyEvent, Remapper};
use keyrx_engine::{Engine, Silent};
use keyrx_migrate::convert;

pub type Sent = Vec<(KeyCode, bool)>;

pub fn config(mappings: Vec<KeyMapping>) -> ConfigRoot {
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

pub fn on_layer(id: u8, mapping: Old) -> KeyMapping {
    KeyMapping::conditional(Condition::ModifierActive(id), vec![mapping])
}

/// Sends `(ms, key, press)` and returns what each engine sent.
pub fn both(config: &ConfigRoot, keys: &[(u64, KeyCode, bool)]) -> (Sent, Sent, Vec<u8>, usize) {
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
