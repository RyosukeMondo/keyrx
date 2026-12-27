#![allow(clippy::unwrap_used, clippy::indexing_slicing)]
use super::*;
use keyrx_engine::KEY_NAMES;

fn hook(scan: u32, extended: bool, vk: u32) -> Raw {
    Raw {
        scan,
        extended,
        vk,
        ..Raw::default()
    }
}

#[test]
fn every_key_with_a_name_can_be_sent_and_comes_back_as_itself() {
    assert!(TABLE.windows(2).all(|two| two[0].0 < two[1].0));
    let mut sent = 0;
    for &(id, name) in KEY_NAMES {
        let Some(place) = Place::of_key(Key(id)) else {
            assert!(NOT_ON_WINDOWS.contains(&name), "{name}");
            continue;
        };
        sent += 1;
        let same = if name == "Zenkaku" { "Grave" } else { name };
        assert_eq!(place.key(), Key::from_name(same), "{name}");
        let Send { vk, scan, extended } = place.send();
        let seen = hook(scan.into(), extended, vk.into());
        assert_eq!(seen.place(), place, "{name} is seen as it was sent");
        assert_eq!(Place::of_number(place.number()), place, "{name}");
        assert!(place.number() < Place::NUMBERS);
    }
    // Zenkaku shares a place, and Pause has a second one.
    assert_eq!(sent, TABLE.len());
}

/// Linux numbers its first keys like the scan codes, so its table says the
/// same in another way.
#[test]
#[cfg(target_os = "linux")]
fn the_linux_table_says_the_same() {
    let mut same = 0;
    // 0x45 is the odd one, 85 is no scan code of a key.
    for code in (1..=88).filter(|c| ![0x45, 84, 85].contains(c)) {
        let theirs = keyrx_os_linux::key_of(code);
        assert_eq!(Place(code).key(), theirs, "{code}");
        same += usize::from(theirs.is_some());
    }
    assert_eq!(same, 85);
    for &(id, name) in KEY_NAMES {
        assert!(keyrx_os_linux::code_of(Key(id)).is_some(), "{name}");
    }
}

/// By hand from the tables of Microsoft: scan code, extended, virtual key.
#[test]
fn known_keys() {
    for (scan, extended, vk, name) in [
        (0x01, false, 0x1B, "Escape"),
        (0x1E, false, 0x41, "A"),
        (0x3A, false, 0x14, "CapsLock"),
        (0x36, true, 0xA1, "RShift"),
        (0x36, false, 0xA1, "RShift"),
        (0x1D, true, 0xA3, "RCtrl"),
        (0x38, true, 0xA5, "RAlt"),
        (0x45, true, 0x90, "NumLock"),
        (0x45, false, 0x90, "NumLock"),
        (0x45, false, 0x13, "Pause"),
        (0x46, true, 0x03, "Pause"),
        (0x46, false, 0x91, "ScrollLock"),
        (0x37, true, 0x2C, "PrintScreen"),
        (0x54, false, 0x2C, "PrintScreen"),
        (0x37, false, 0x6A, "NumpadMultiply"),
        (0x35, true, 0x6F, "NumpadDivide"),
        (0x1C, true, 0x0D, "NumpadEnter"),
        (0x4B, true, 0x25, "Left"),
        (0x4B, false, 0x25, "Numpad4"),
        (0x73, false, 0xE2, "Ro"),
        (0x7D, false, 0xDC, "Yen"),
        (0x79, false, 0x1C, "Henkan"),
        (0x7B, false, 0x1D, "Muhenkan"),
        (0x70, false, 0xF2, "KatakanaHiragana"),
        (0x29, false, 0xF3, "Grave"),
        (0x29, true, 0xF3, "Grave"),
        (0x5D, true, 0x5D, "Menu"),
        (0x64, false, 0x7C, "F13"),
        (0x76, false, 0x87, "F24"),
        (0, false, 0xAF, "VolumeUp"),
        (0x30, true, 0xAF, "VolumeUp"),
    ] {
        let key = hook(scan, extended, vk).place().key();
        assert_eq!(key, Key::from_name(name), "{scan:#x} {extended}");
    }
    let unnamed = hook(0, false, 0xB5).place();
    assert_eq!((unnamed.key(), unnamed.send().vk), (None, 0xB5));
    let unnamed = hook(0x6D, true, 0xB5).place();
    let Send { vk, scan, extended } = unnamed.send();
    assert_eq!((unnamed.key(), vk, scan, extended), (None, 0, 0x6D, true));
}

#[test]
fn what_windows_makes_up_is_no_key() {
    assert!(hook(0x21D, false, 0xA2).is_made_up(), "Ctrl of AltGr");
    assert!(hook(0x22A, false, 0xA0).is_made_up());
    assert!(hook(0x236, true, 0xA1).is_made_up());
    assert!(!hook(0x1D, false, 0xA2).is_made_up());
    assert!(!hook(0x36, true, 0xA1).is_made_up());
}

#[test]
fn only_the_japanese_keys_have_no_release() {
    for (scan, extended, vk, expected) in [
        (0x29, false, 0xF3, true),
        (0x29, false, 0xF4, true),
        (0x3A, false, 0xF0, true),
        (0x70, false, 0xF2, true),
        (0x3A, false, 0x14, false),
        (0x29, false, 0xC0, false),
        (0x7B, false, 0x1D, false),
        // Moved by a map in the registry.
        (0x3A, true, 0xF0, false),
        (0x1E, false, 0x41, false),
    ] {
        assert_eq!(hook(scan, extended, vk).has_no_release(), expected);
    }
}

/// The numbers are those of `RAWKEYBOARD` for a USB and a PS/2 keyboard.
#[test]
fn raw_input_names_the_same_key_as_the_hook() {
    const UP: u16 = 1;
    const E0: u16 = 2;
    const E1: u16 = 4;
    let key = |make, flags, vk| Raw::told(make, flags, vk, 0, 7).map(|raw| (raw.place(), raw.down));
    let place = |name| Place::of_key(Key::from_name(name).unwrap()).unwrap();
    for (make, flags, vk, name) in [
        (0x1E, 0, 0x41, "A"),
        (0x1D, 0, 0x11, "LCtrl"),
        (0x1D, E0, 0x11, "RCtrl"),
        (0x2A, 0, 0x10, "LShift"),
        (0x36, 0, 0x10, "RShift"),
        (0x38, E0, 0x12, "RAlt"),
        (0x4B, 0, 0x64, "Numpad4"),
        (0x4B, E0, 0x25, "Left"),
        (0x1C, E0, 0x0D, "NumpadEnter"),
        (0x45, 0, 0x90, "NumLock"),
        (0x1D, E1, 0x13, "Pause"),
        (0x37, E0, 0x2C, "PrintScreen"),
        (0x5B, E0, 0x5B, "LMeta"),
        (0, 0, 0xB3, "MediaPlayPause"),
    ] {
        assert_eq!(key(make, flags, vk), Some((place(name), true)), "{name}");
        assert_eq!(key(make, flags | UP, vk), Some((place(name), false)));
    }
    // What a PS/2 keyboard says around the arrows, and after Pause.
    assert_eq!(key(0x2A, E0, 0xFF), None);
    assert_eq!(key(0x45, 0, 0xFF), None);
    let raw = Raw::told(0x1E, 0, 0x41, 0x4B58_0002, 7).unwrap();
    assert_eq!((raw.extra, raw.time, raw.injected), (0x4B58_0002, 7, false));
}
