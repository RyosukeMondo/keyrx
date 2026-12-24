//! Made-up configurations and a small, repeatable random number generator.

use keyrx_core::config::{
    BaseKeyMapping as Old, Condition, ConditionItem, ConfigRoot, DeviceConfig, DeviceIdentifier,
    KeyCode, KeyMapping, Metadata, Version,
};

/// SplitMix64: the same seed always gives the same numbers.
#[derive(Clone, Debug)]
pub struct Random(pub u64);

impl Random {
    pub fn number(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// 0 to `limit - 1`; 0 if `limit` is 0.
    pub fn below(&mut self, limit: u64) -> u64 {
        self.number().checked_rem(limit).unwrap_or(0)
    }

    pub fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }

    pub fn pick<T: Copy>(&mut self, from: &[T]) -> Option<T> {
        let at = self.below(from.len() as u64);
        from.get(usize::try_from(at).ok()?).copied()
    }

    /// A number up to `max` for a field of the old format.
    fn small(&mut self, max: u8) -> u8 {
        u8::try_from(self.below(u64::from(max))).unwrap_or(0)
    }

    fn millis(&mut self) -> u16 {
        self.pick(&[0, 1, 50, 120, 200, 200, 350, 1500])
            .unwrap_or(200)
    }
}

const INPUTS: &[KeyCode] = &[
    KeyCode::A,
    KeyCode::S,
    KeyCode::D,
    KeyCode::F,
    KeyCode::J,
    KeyCode::K,
    KeyCode::Space,
    KeyCode::CapsLock,
    KeyCode::LShift,
    KeyCode::Tab,
];

const OUTPUTS: &[KeyCode] = &[
    KeyCode::A,
    KeyCode::B,
    KeyCode::Num1,
    KeyCode::Escape,
    KeyCode::Left,
    KeyCode::LShift,
    KeyCode::LCtrl,
    KeyCode::RAlt,
];

const MODIFIERS: &[KeyCode] = &[KeyCode::LShift, KeyCode::LCtrl, KeyCode::LAlt];

fn mapping(r: &mut Random, from: KeyCode) -> Old {
    let to = r.pick(OUTPUTS).unwrap_or(KeyCode::B);
    let modifier = r.pick(MODIFIERS).unwrap_or(KeyCode::LShift);
    let hold = if r.chance(75) { modifier } else { to };
    let tap = r.chance(80).then_some(to);
    let (layer, threshold_ms) = (r.small(3), r.millis());
    match r.below(12) {
        0..=2 => Old::Simple { from, to },
        3 => Old::Modifier {
            from,
            modifier_id: layer,
        },
        4 => Old::Lock {
            from,
            lock_id: r.small(2),
        },
        5 | 6 => Old::TapHold {
            from,
            tap: to,
            hold_modifier: layer,
            threshold_ms,
        },
        7 => Old::ModifiedOutput {
            from,
            to,
            shift: r.chance(50),
            ctrl: r.chance(30),
            alt: r.chance(20),
            win: r.chance(10),
        },
        8 => Old::HoldOnly {
            from,
            hold_modifier: layer,
            threshold_ms,
        },
        9 => match r.below(3) {
            0 => Old::Sequence {
                from,
                keys: (0..r.below(4)).filter_map(|_| r.pick(OUTPUTS)).collect(),
            },
            _ => Old::OneShot {
                from,
                modifier,
                timeout_ms: threshold_ms,
            },
        },
        10 => Old::TapHoldKey {
            from,
            tap,
            hold,
            threshold_ms,
        },
        _ => Old::TapHoldKeyTimeoutOnly {
            from,
            tap,
            hold,
            threshold_ms,
        },
    }
}

fn item(r: &mut Random) -> ConditionItem {
    match r.below(10) {
        0..=5 => ConditionItem::ModifierActive(r.small(3)),
        6 | 7 => ConditionItem::LockActive(r.small(2)),
        8 => ConditionItem::ImeActive,
        _ => ConditionItem::InputLanguage(tag(r)),
    }
}

fn tag(r: &mut Random) -> String {
    r.pick(&["ja", "ja", "JA", "ja-JP", "en", "ja_jp"])
        .unwrap_or("ja")
        .into()
}

fn condition(r: &mut Random) -> Condition {
    match r.below(10) {
        0..=3 => Condition::ModifierActive(r.small(3)),
        4 => Condition::LockActive(r.small(2)),
        5 | 6 => Condition::AllActive(vec![item(r), item(r)]),
        7 | 8 => Condition::NotActive((0..=r.below(3)).map(|_| item(r)).collect()),
        _ => Condition::DeviceMatches("*b".into()),
    }
}

/// A configuration with every kind of rule and condition, for one or two
/// kinds of keyboard.
#[must_use]
pub fn config(r: &mut Random) -> ConfigRoot {
    let patterns: &[&str] = match r.below(10) {
        0..=6 => &["*"],
        7 => &["*a", "*"],
        8 => &["K*b*", "*"],
        _ => &["usb*BOARD*", "*b"],
    };
    let devices = patterns.iter().map(|pattern| {
        let mut mappings = Vec::new();
        for &from in INPUTS {
            if r.chance(60) {
                mappings.push(KeyMapping::Base(mapping(r, from)));
            }
        }
        for _ in 0..r.below(5) {
            let condition = condition(r);
            let keys = INPUTS.iter().copied().filter(|_| r.chance(40));
            let keys: Vec<_> = keys.collect();
            mappings.push(KeyMapping::Conditional {
                condition,
                mappings: keys.into_iter().map(|from| mapping(r, from)).collect(),
            });
        }
        DeviceConfig {
            identifier: DeviceIdentifier {
                pattern: (*pattern).into(),
            },
            mappings,
        }
    });
    ConfigRoot {
        version: Version::current(),
        devices: devices.collect(),
        metadata: Metadata {
            compilation_timestamp: 0,
            compiler_version: String::new(),
            source_hash: String::new(),
        },
    }
}
