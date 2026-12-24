//! The one table between Linux key codes and keyrx keys.
//!
//! Codes are the `KEY_*` numbers of `linux/input-event-codes.h`. A code that is
//! not here has no name in keyrx and is passed on as it is.

use keyrx_engine::Key;

/// Linux code, key; sorted by code. Each code and each key is here once.
const TABLE: &[(u16, Key)] = &[
    (1, Key(0x200)),   // ESC = Escape
    (2, Key(0x021)),   // 1 = Num1
    (3, Key(0x022)),   // 2 = Num2
    (4, Key(0x023)),   // 3 = Num3
    (5, Key(0x024)),   // 4 = Num4
    (6, Key(0x025)),   // 5 = Num5
    (7, Key(0x026)),   // 6 = Num6
    (8, Key(0x027)),   // 7 = Num7
    (9, Key(0x028)),   // 8 = Num8
    (10, Key(0x029)),  // 9 = Num9
    (11, Key(0x020)),  // 0 = Num0
    (12, Key(0x229)),  // Minus
    (13, Key(0x22A)),  // Equal
    (14, Key(0x202)),  // Backspace
    (15, Key(0x203)),  // Tab
    (16, Key(0x010)),  // Q
    (17, Key(0x016)),  // W
    (18, Key(0x004)),  // E
    (19, Key(0x011)),  // R
    (20, Key(0x013)),  // T
    (21, Key(0x018)),  // Y
    (22, Key(0x014)),  // U
    (23, Key(0x008)),  // I
    (24, Key(0x00E)),  // O
    (25, Key(0x00F)),  // P
    (26, Key(0x220)),  // LEFTBRACE = LeftBracket
    (27, Key(0x221)),  // RIGHTBRACE = RightBracket
    (28, Key(0x201)),  // Enter
    (29, Key(0x102)),  // LEFTCTRL = LCtrl
    (30, Key(0x000)),  // A
    (31, Key(0x012)),  // S
    (32, Key(0x003)),  // D
    (33, Key(0x005)),  // F
    (34, Key(0x006)),  // G
    (35, Key(0x007)),  // H
    (36, Key(0x009)),  // J
    (37, Key(0x00A)),  // K
    (38, Key(0x00B)),  // L
    (39, Key(0x223)),  // Semicolon
    (40, Key(0x224)),  // APOSTROPHE = Quote
    (41, Key(0x228)),  // Grave
    (42, Key(0x100)),  // LEFTSHIFT = LShift
    (43, Key(0x222)),  // Backslash
    (44, Key(0x019)),  // Z
    (45, Key(0x017)),  // X
    (46, Key(0x002)),  // C
    (47, Key(0x015)),  // V
    (48, Key(0x001)),  // B
    (49, Key(0x00D)),  // N
    (50, Key(0x00C)),  // M
    (51, Key(0x225)),  // Comma
    (52, Key(0x226)),  // DOT = Period
    (53, Key(0x227)),  // Slash
    (54, Key(0x101)),  // RIGHTSHIFT = RShift
    (55, Key(0x23B)),  // KPASTERISK = NumpadMultiply
    (56, Key(0x104)),  // LEFTALT = LAlt
    (57, Key(0x204)),  // Space
    (58, Key(0x205)),  // CapsLock
    (59, Key(0x030)),  // F1
    (60, Key(0x031)),  // F2
    (61, Key(0x032)),  // F3
    (62, Key(0x033)),  // F4
    (63, Key(0x034)),  // F5
    (64, Key(0x035)),  // F6
    (65, Key(0x036)),  // F7
    (66, Key(0x037)),  // F8
    (67, Key(0x038)),  // F9
    (68, Key(0x039)),  // F10
    (69, Key(0x206)),  // NumLock
    (70, Key(0x207)),  // ScrollLock
    (71, Key(0x237)),  // KP7 = Numpad7
    (72, Key(0x238)),  // KP8 = Numpad8
    (73, Key(0x239)),  // KP9 = Numpad9
    (74, Key(0x23C)),  // KPMINUS = NumpadSubtract
    (75, Key(0x234)),  // KP4 = Numpad4
    (76, Key(0x235)),  // KP5 = Numpad5
    (77, Key(0x236)),  // KP6 = Numpad6
    (78, Key(0x23D)),  // KPPLUS = NumpadAdd
    (79, Key(0x231)),  // KP1 = Numpad1
    (80, Key(0x232)),  // KP2 = Numpad2
    (81, Key(0x233)),  // KP3 = Numpad3
    (82, Key(0x230)),  // KP0 = Numpad0
    (83, Key(0x23F)),  // KPDOT = NumpadDecimal
    (85, Key(0x300)),  // ZENKAKUHANKAKU = Zenkaku
    (86, Key(0x320)),  // 102ND = Iso102nd
    (87, Key(0x03A)),  // F11
    (88, Key(0x03B)),  // F12
    (89, Key(0x306)),  // Ro
    (90, Key(0x301)),  // Katakana
    (91, Key(0x302)),  // Hiragana
    (92, Key(0x303)),  // Henkan
    (93, Key(0x307)),  // KatakanaHiragana
    (94, Key(0x304)),  // Muhenkan
    (96, Key(0x23E)),  // KPENTER = NumpadEnter
    (97, Key(0x103)),  // RIGHTCTRL = RCtrl
    (98, Key(0x23A)),  // KPSLASH = NumpadDivide
    (99, Key(0x208)),  // SYSRQ = PrintScreen
    (100, Key(0x105)), // RIGHTALT = RAlt
    (102, Key(0x20C)), // Home
    (103, Key(0x212)), // Up
    (104, Key(0x20E)), // PageUp
    (105, Key(0x210)), // Left
    (106, Key(0x211)), // Right
    (107, Key(0x20D)), // End
    (108, Key(0x213)), // Down
    (109, Key(0x20F)), // PageDown
    (110, Key(0x20A)), // Insert
    (111, Key(0x20B)), // Delete
    (113, Key(0x250)), // Mute
    (114, Key(0x251)), // VolumeDown
    (115, Key(0x252)), // VolumeUp
    (116, Key(0x260)), // Power
    (119, Key(0x209)), // Pause
    (122, Key(0x310)), // Hangeul
    (123, Key(0x311)), // Hanja
    (124, Key(0x305)), // Yen
    (125, Key(0x106)), // LEFTMETA = LMeta
    (126, Key(0x107)), // RIGHTMETA = RMeta
    (127, Key(0x290)), // COMPOSE = Menu
    (128, Key(0x273)), // STOP = BrowserStop
    (131, Key(0x294)), // Undo
    (133, Key(0x297)), // Copy
    (134, Key(0x293)), // OPEN = Execute
    (135, Key(0x298)), // Paste
    (136, Key(0x299)), // Find
    (137, Key(0x296)), // Cut
    (138, Key(0x291)), // Help
    (140, Key(0x281)), // CALC = AppCalculator
    (142, Key(0x261)), // Sleep
    (143, Key(0x262)), // WAKEUP = Wake
    (155, Key(0x280)), // MAIL = AppMail
    (156, Key(0x275)), // BOOKMARKS = BrowserFavorites
    (157, Key(0x282)), // COMPUTER = AppMyComputer
    (158, Key(0x270)), // BACK = BrowserBack
    (159, Key(0x271)), // FORWARD = BrowserForward
    (163, Key(0x256)), // NEXTSONG = MediaNext
    (164, Key(0x253)), // PLAYPAUSE = MediaPlayPause
    (165, Key(0x255)), // PREVIOUSSONG = MediaPrevious
    (166, Key(0x254)), // STOPCD = MediaStop
    (172, Key(0x276)), // HOMEPAGE = BrowserHome
    (173, Key(0x272)), // REFRESH = BrowserRefresh
    (182, Key(0x295)), // Redo
    (183, Key(0x240)), // F13
    (184, Key(0x241)), // F14
    (185, Key(0x242)), // F15
    (186, Key(0x243)), // F16
    (187, Key(0x244)), // F17
    (188, Key(0x245)), // F18
    (189, Key(0x246)), // F19
    (190, Key(0x247)), // F20
    (191, Key(0x248)), // F21
    (192, Key(0x249)), // F22
    (193, Key(0x24A)), // F23
    (194, Key(0x24B)), // F24
    (217, Key(0x274)), // SEARCH = BrowserSearch
    (353, Key(0x292)), // Select
];

/// The key a Linux code stands for.
#[must_use]
pub fn key_of(code: u16) -> Option<Key> {
    let at = TABLE.binary_search_by_key(&code, |&(c, _)| c).ok()?;
    TABLE.get(at).map(|&(_, key)| key)
}

/// The Linux code of a key.
#[must_use]
pub fn code_of(key: Key) -> Option<u16> {
    TABLE
        .iter()
        .find(|&&(_, k)| k == key)
        .map(|&(code, _)| code)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]
    use super::*;
    use keyrx_engine::KEY_NAMES;

    #[test]
    fn every_key_with_a_name_has_one_code() {
        assert!(TABLE.windows(2).all(|two| two[0].0 < two[1].0));
        assert_eq!(TABLE.len(), KEY_NAMES.len());
        for &(id, name) in KEY_NAMES {
            let code = code_of(Key(id));
            assert_eq!(code.and_then(key_of), Some(Key(id)), "{name}");
        }
    }

    /// Some by hand from the kernel's header, against a shifted table.
    #[test]
    fn known_codes() {
        for (code, name) in [
            (1, "Escape"),
            (2, "Num1"),
            (11, "Num0"),
            (30, "A"),
            (57, "Space"),
            (58, "CapsLock"),
            (86, "Iso102nd"),
            (89, "Ro"),
            (92, "Henkan"),
            (94, "Muhenkan"),
            (97, "RCtrl"),
            (124, "Yen"),
            (127, "Menu"),
            (183, "F13"),
        ] {
            assert_eq!(key_of(code), Key::from_name(name), "{name}");
        }
        assert_eq!(key_of(224), None, "brightness has no name");
    }
}
