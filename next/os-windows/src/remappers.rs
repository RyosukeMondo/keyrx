//! Programs that change keys. Two of them take the keys from each other, see
//! `docs/rebuild/28-yamy.md`. Only names of this list are ever said; all other
//! programs are forgotten at once.

/// Beginning of the file name in small letters, and the name people know. One
/// that ends with `.exe` must be equal. Not checked against the programs
/// themselves.
const KNOWN: [(&str, &str); 18] = [
    ("yamy.exe", "yamy"),
    ("yamy32", "yamy"),
    ("yamy64", "yamy"),
    ("nyamy", "nyamy"),
    ("mayu", "mayu"),
    ("autohotkey", "AutoHotkey"),
    ("alt-ime-ahk", "alt-ime-ahk"),
    (
        "powertoys.keyboardmanagerengine",
        "PowerToys Keyboard Manager",
    ),
    ("keyrx_daemon", "the old keyrx"),
    ("kanata", "kanata"),
    ("kmonad", "KMonad"),
    ("keyhac", "Keyhac"),
    ("keymapper", "keymapper"),
    ("capsicain", "capsicain"),
    ("dual-key-remap", "dual-key-remap"),
    ("rewasd", "reWASD"),
    ("hidmacros", "HIDMacros"),
    ("luamacros", "LuaMacros"),
];

/// Every running script of `AutoHotkey` has a hidden window of this class, also
/// one that was made into a program with a name of its own (manual of
/// `AutoHotkey`, "The Script's Main Window").
pub const SCRIPT_WINDOW: (&str, &str) = ("AutoHotkey", "AutoHotkey");

/// The name people know, if this program changes keys.
#[must_use]
pub fn known(file: &str) -> Option<&'static str> {
    let file = file.to_lowercase();
    let is = |start: &str| {
        if start.ends_with(".exe") {
            file == start
        } else {
            file.starts_with(start)
        }
    };
    KNOWN
        .iter()
        .find(|(start, _)| is(start))
        .map(|found| found.1)
}

/// Each name once, sorted, so that the same programs give the same list.
#[must_use]
pub fn names<'a>(files: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let names = files.into_iter().filter_map(known);
    let names: std::collections::BTreeSet<_> = names.collect();
    names.into_iter().map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_remapper_is_known_by_any_of_its_programs() {
        for (file, name) in [
            ("yamy64.exe", Some("yamy")),
            ("YAMY.EXE", Some("yamy")),
            // Only helps yamy.
            ("yamyd32.exe", None),
            ("AutoHotkey64_UIA.exe", Some("AutoHotkey")),
            (
                "PowerToys.KeyboardManagerEngine.exe",
                Some("PowerToys Keyboard Manager"),
            ),
            ("PowerToys.exe", None),
            ("keyrx.exe", None),
            ("keyrx-background.exe", None),
            ("explorer.exe", None),
            // It types whole texts and leaves the keys alone.
            ("espansod.exe", None),
        ] {
            assert_eq!(known(file), name, "{file}");
        }
        let files = ["yamy64.exe", "kanata.exe", "x.exe", "yamy32.exe"];
        assert_eq!(names(files), ["kanata", "yamy"]);
    }
}
