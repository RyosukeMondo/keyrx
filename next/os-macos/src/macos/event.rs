//! Between the events of macOS and plain numbers.

use objc2::rc::autoreleasepool;
use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType};
use objc2_core_foundation::{CFRetained, CGPoint};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventType,
};

use crate::events::{media_data, media_of, Raw, What};
use crate::keys::MEDIA;
use crate::machine::Press;

/// Written into every event of keyrx: "KY".
pub const OURS: i64 = 0x4B59_0001;

/// `kCGEventSourceUserData` and so on, by their numbers in `CGEventTypes.h`.
const REPEATS: CGEventField = CGEventField(8);
const CODE: CGEventField = CGEventField(9);
const LAYOUT: CGEventField = CGEventField(10);
const PROGRAM: CGEventField = CGEventField(41);
const MARK: CGEventField = CGEventField(42);
/// The number of the keyboard in the registry. Not documented: other programs
/// use it, and nobody has compared it with a real keyboard for keyrx yet.
const SENDER: CGEventField = CGEventField(87);

/// `NSSystemDefined`, and its subtype for media keys.
const SYSTEM_DEFINED: CGEventType = CGEventType(14);
const MEDIA_KEYS: i16 = 8;

pub const MOUSE: [CGEventType; 10] = [
    CGEventType::LeftMouseDown,
    CGEventType::LeftMouseUp,
    CGEventType::RightMouseDown,
    CGEventType::RightMouseUp,
    CGEventType::LeftMouseDragged,
    CGEventType::RightMouseDragged,
    CGEventType::OtherMouseDown,
    CGEventType::OtherMouseUp,
    CGEventType::OtherMouseDragged,
    CGEventType::ScrollWheel,
];
const KEYS: [CGEventType; 4] = [
    CGEventType::KeyDown,
    CGEventType::KeyUp,
    CGEventType::FlagsChanged,
    SYSTEM_DEFINED,
];

/// The events that the tap wants, as macOS asks for them.
#[must_use]
pub fn mask() -> u64 {
    let all = MOUSE.iter().chain(&KEYS);
    all.fold(0, |mask, kind| mask | 1 << kind.0)
}

fn number(event: &CGEvent, field: CGEventField) -> i64 {
    CGEvent::integer_value_field(Some(event), field)
}

/// Not from a device: this program made it, or another one.
pub fn is_by_program(event: &CGEvent) -> bool {
    number(event, MARK) == OURS || number(event, PROGRAM) != 0
}

/// `None`: it is no key.
#[must_use]
pub fn read(kind: CGEventType, event: &CGEvent) -> Option<Raw> {
    let code = || u16::try_from(number(event, CODE)).unwrap_or(u16::MAX);
    let what = match kind {
        CGEventType::KeyDown | CGEventType::KeyUp => What::Key {
            code: code(),
            down: kind == CGEventType::KeyDown,
            again: number(event, REPEATS) != 0,
        },
        CGEventType::FlagsChanged => What::Modifier { code: code() },
        SYSTEM_DEFINED => media(event)?,
        _ => return None,
    };
    Some(Raw {
        sender: number(event, SENDER).cast_unsigned(),
        what,
        flags: CGEvent::flags(Some(event)).0,
        layout: number(event, LAYOUT),
        by_program: is_by_program(event),
    })
}

fn media(event: &CGEvent) -> Option<What> {
    autoreleasepool(|_| {
        let event = NSEvent::eventWithCGEvent(event)?;
        (event.subtype().0 == MEDIA_KEYS).then(|| media_of(event.data1() as i64))
    })
}

/// Where the events of keyrx come from.
#[must_use]
pub fn source() -> Option<CFRetained<CGEventSource>> {
    let source = CGEventSource::new(CGEventSourceStateID::CombinedSessionState)?;
    // Else macOS holds real keys and the mouse back for a moment after each.
    CGEventSource::set_local_events_suppression_interval(Some(&source), 0.0);
    Some(source)
}

/// `None`: macOS has no such key, or no memory.
#[must_use]
pub fn write(press: &Press, source: Option<&CGEventSource>) -> Option<CFRetained<CGEvent>> {
    let code = press.place.code()?;
    let event = if press.place.is_media() {
        media_event(code & !MEDIA, press)?
    } else {
        let event = CGEvent::new_keyboard_event(source, code, press.down)?;
        if press.place.is_flag() {
            CGEvent::set_type(Some(&event), CGEventType::FlagsChanged);
        }
        let set = |field, value| CGEvent::set_integer_value_field(Some(&event), field, value);
        set(REPEATS, i64::from(press.again));
        // It decides what a code types: "[" or "@" on a Japanese keyboard.
        if press.layout != 0 {
            set(LAYOUT, press.layout);
        }
        event
    };
    CGEvent::set_flags(Some(&event), CGEventFlags(press.flags));
    CGEvent::set_integer_value_field(Some(&event), MARK, OURS);
    Some(event)
}

fn media_event(number: u16, press: &Press) -> Option<CFRetained<CGEvent>> {
    let state = if press.down { 0xA00 } else { 0xB00 };
    let data = media_data(number, press.down, press.again) as isize;
    let nowhere = CGPoint { x: 0.0, y: 0.0 };
    autoreleasepool(|_| {
        let event = NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
            NSEventType::SystemDefined,
            nowhere,
            NSEventModifierFlags(state),
            0.0,
            0,
            None,
            MEDIA_KEYS,
            data,
            -1,
        )?;
        event.CGEvent().map(Into::into)
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::keys::{Meaning, Place, CAPS_LOCK};

    /// Makes events and reads them again. Nothing is sent and nothing heard.
    #[test]
    fn every_key_is_read_as_it_was_written() {
        let source = source();
        for place in Place::all().filter(|p| p.code().is_some() && *p != CAPS_LOCK) {
            for (down, again) in [(true, false), (true, true), (false, false)] {
                let flags = place.modifier().filter(|_| down).unwrap_or(0);
                let press = Press {
                    place,
                    down,
                    again: again && place.repeats(),
                    flags: flags | place.own_flags(),
                    layout: 42,
                };
                let event = write(&press, source.as_deref()).unwrap();
                let raw = read(CGEvent::r#type(Some(&event)), &event).unwrap();
                assert!(raw.by_program, "{place:?}");
                let (read, kind) = raw.read(Meaning::default()).unwrap();
                assert_eq!(
                    read,
                    Place::of_code(place.code().unwrap(), Meaning::default())
                );
                assert_eq!(kind == crate::events::Kind::Up, !down, "{place:?}");
                assert_eq!(kind == crate::events::Kind::Again, press.again, "{place:?}");
                if !place.is_media() {
                    assert_eq!((raw.flags, raw.layout), (press.flags, 42), "{place:?}");
                }
            }
        }
    }

    /// macOS itself knows which flags belong to a key.
    #[test]
    fn the_flags_of_a_key_are_those_of_macos() {
        /// Set in every event that a program makes.
        const NOT_COALESCED: u64 = 0x100 | 0x2000_0000;
        let mut wrong = Vec::new();
        for place in Place::all().filter(|p| !p.is_media() && *p != CAPS_LOCK) {
            let Some(code) = place.code() else { continue };
            let private = CGEventSource::new(CGEventSourceStateID::Private);
            let event = CGEvent::new_keyboard_event(private.as_deref(), code, true).unwrap();
            let theirs = CGEvent::flags(Some(&event)).0 & !NOT_COALESCED;
            let ours = place.own_flags() | place.modifier().unwrap_or(0);
            if theirs != ours {
                wrong.push(format!("{place:x?}: {theirs:x}, not {ours:x}"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
