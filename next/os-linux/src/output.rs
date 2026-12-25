//! The keyboard that keyrx types on: a uinput device.

use evdev::uinput::{VirtualDevice, VirtualDeviceBuilder};
use evdev::{AttributeSet, EventType, InputEvent, Key, RelativeAxisType};
use keyrx_host::os::{OsError, Signal, State};

use crate::keys::code_of;

/// How the name of every output begins, the old daemon's, too. A device called
/// like this is never taken.
pub const OUTPUT_PREFIX: &str = "keyrx-out-";

/// The variable that names the output, for tools that have to find it. The
/// process id is used without it.
pub const OUTPUT_NAME: &str = "KEYRX_OUTPUT_NAME";

/// Keys end here (`KEY_MAX`).
const LAST_KEY: u16 = 0x2ff;

/// Buttons of joysticks, tablets and touch screens. An output that had them
/// could be taken for one of those.
const NOT_KEYS: [std::ops::RangeInclusive<u16>; 4] = [
    0x100..=0x10f,
    0x118..=0x15f,
    0x220..=0x223,
    0x2c0..=LAST_KEY,
];

pub struct Output(VirtualDevice);

impl Output {
    /// # Errors
    ///
    /// Usually that `/dev/uinput` is not there or not allowed.
    pub fn create() -> Result<Self, OsError> {
        let suffix = std::env::var(OUTPUT_NAME).ok().filter(|n| !n.is_empty());
        let suffix = suffix.unwrap_or_else(|| std::process::id().to_string());
        // The kernel has room for 79 bytes.
        let name: String = format!("{OUTPUT_PREFIX}{suffix}")
            .chars()
            .filter(char::is_ascii)
            .take(70)
            .collect();
        // Everything a keyboard can have, so that all it says can be passed on.
        let is_key = |code: &u16| !NOT_KEYS.iter().any(|range| range.contains(code));
        let keys: AttributeSet<Key> = (1..=LAST_KEY).filter(is_key).map(Key::new).collect();
        let axes: AttributeSet<RelativeAxisType> = (0..=0x0f).map(RelativeAxisType).collect();
        let build = || {
            VirtualDeviceBuilder::new()?
                .name(&name)
                .with_keys(&keys)?
                .with_relative_axes(&axes)?
                .build()
        };
        build().map(Self).map_err(|e| {
            OsError(format!(
                "no output keyboard can be made with /dev/uinput: {e}; \
                 see next/os-linux/system/README.md for the group and the udev rule"
            ))
        })
    }

    pub fn send(&mut self, signals: &[Signal]) -> std::io::Result<()> {
        let report = InputEvent::new(EventType::SYNCHRONIZATION, 0, 0);
        let mut events = Vec::with_capacity(signals.len() * 2);
        for signal in signals {
            let Some(event) = event_of(*signal) else {
                continue;
            };
            // A report after each: programs may handle the keys of one report
            // in any order.
            if !events.is_empty() {
                events.push(report);
            }
            events.push(event);
        }
        if events.is_empty() {
            return Ok(());
        }
        // `emit` adds the last report.
        self.0.emit(&events)
    }
}

fn event_of(signal: Signal) -> Option<InputEvent> {
    let key = |code, value| InputEvent::new(EventType::KEY, code, value);
    match signal {
        // Every key has a code: see the test of the table.
        Signal::Key { key: k, press } => code_of(k).map(|code| key(code, i32::from(press))),
        Signal::Unnamed { code, state } => {
            let value = match state {
                State::Up => 0,
                State::Down => 1,
                State::Repeat => 2,
            };
            u16::try_from(code).ok().map(|code| key(code, value))
        }
        Signal::Motion { axis, by } => Some(InputEvent::new(EventType::RELATIVE, axis, by)),
    }
}
