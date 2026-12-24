//! Programs that change keys and would spoil the measurement. Only names of
//! this list are ever shown or saved; all others are dropped at once.

/// Beginning of the file name in small letters, and the name to show. A name
/// that ends with `.exe` must be equal.
const KNOWN: [(&str, &str); 22] = [
    ("yamy.exe", "yamy"),
    ("yamy32", "yamy"),
    ("yamy64", "yamy"),
    ("yamyd32", "yamy"),
    ("yamyd64", "yamy"),
    ("nyamy", "nyamy"),
    ("mayu", "窓使いの憂鬱"),
    ("autohotkey", "AutoHotkey"),
    ("alt-ime-ahk", "alt-ime-ahk"),
    (
        "powertoys.keyboardmanagerengine",
        "PowerToysのKeyboard Manager",
    ),
    ("keyrx_daemon", "keyrx"),
    ("keyrx.exe", "keyrx"),
    ("kanata", "kanata"),
    ("kmonad", "KMonad"),
    ("keyhac", "Keyhac"),
    ("keymapper", "keymapper"),
    ("capsicain", "capsicain"),
    ("dual-key-remap", "dual-key-remap"),
    ("rewasd", "reWASD"),
    ("espanso", "espanso"),
    ("hidmacros", "HIDMacros"),
    ("luamacros", "LuaMacros"),
];

/// The name to show, if this program changes keys.
#[must_use]
pub fn known(file: &str) -> Option<&'static str> {
    let file = file.to_lowercase();
    let is = |start: &str| match start.ends_with(".exe") {
        true => file == start,
        false => file.starts_with(start),
    };
    let found = KNOWN.iter().find(|(start, _)| is(start))?;
    Some(found.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_remapper_is_known_by_any_of_its_programs() {
        for (file, name) in [
            ("yamy64.exe", Some("yamy")),
            ("YAMY.EXE", Some("yamy")),
            ("yamyd32", Some("yamy")),
            ("AutoHotkey64_UIA.exe", Some("AutoHotkey")),
            (
                "PowerToys.KeyboardManagerEngine.exe",
                Some("PowerToysのKeyboard Manager"),
            ),
            ("PowerToys.exe", None),
            ("keyrx-os-windows-probe.exe", None),
            ("TeamViewer.exe", None),
            ("explorer.exe", None),
        ] {
            assert_eq!(known(file), name, "{file}");
        }
    }
}
