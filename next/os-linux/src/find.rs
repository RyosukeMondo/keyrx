//! Finds keyboards in sysfs, without opening a device.
//!
//! Opening every node to ask what it is would be slow (closing one takes about
//! 15 ms) and is nobody's business for devices that are not used.

use std::path::{Path, PathBuf};

use evdev::Key;
use keyrx_host::os::{Keyboard, KeyboardId, OsError};

use crate::output::OUTPUT_PREFIX;

const SYSFS: &str = "/sys/class/input";
const NODES: &str = "/dev/input";

/// A device needs most letters to be a keyboard. Power buttons, mice and
/// remote controls have keys, too.
const LETTERS: [Key; 26] = [
    Key::KEY_A,
    Key::KEY_B,
    Key::KEY_C,
    Key::KEY_D,
    Key::KEY_E,
    Key::KEY_F,
    Key::KEY_G,
    Key::KEY_H,
    Key::KEY_I,
    Key::KEY_J,
    Key::KEY_K,
    Key::KEY_L,
    Key::KEY_M,
    Key::KEY_N,
    Key::KEY_O,
    Key::KEY_P,
    Key::KEY_Q,
    Key::KEY_R,
    Key::KEY_S,
    Key::KEY_T,
    Key::KEY_U,
    Key::KEY_V,
    Key::KEY_W,
    Key::KEY_X,
    Key::KEY_Y,
    Key::KEY_Z,
];
const ENOUGH_LETTERS: usize = 20;

/// `EV_KEY` and `EV_ABS` in `capabilities/ev`; `ABS_X` in `capabilities/abs`.
const KEYS: usize = 1;
const POSITIONS: usize = 3;
const X_POSITION: usize = 0;

/// A keyboard in sysfs.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Found {
    /// Its folder in sysfs. The kernel numbers devices upwards, so another
    /// keyboard, or the same one plugged in again, has another.
    pub device: PathBuf,
    /// Its `/dev/input/eventN`.
    pub node: PathBuf,
    /// Its name, then all else it is known by.
    pub names: Vec<String>,
}

/// Every keyboard of the computer, but not the outputs of keyrx.
///
/// # Errors
///
/// When sysfs cannot be read.
pub fn find() -> std::io::Result<Vec<Found>> {
    find_in(Path::new(SYSFS), Path::new(NODES))
}

fn find_in(sysfs: &Path, nodes: &Path) -> std::io::Result<Vec<Found>> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(sysfs)? {
        let entry = entry?;
        let node = entry.file_name();
        let number = node.to_str().and_then(|n| n.strip_prefix("event"));
        let Some(number) = number.and_then(|n| n.parse::<u32>().ok()) else {
            continue;
        };
        // A device that goes away meanwhile is simply not there.
        if let Some(names) = names_of_keyboard(&entry.path().join("device")) {
            let device = entry.path().canonicalize().unwrap_or(entry.path());
            let node = nodes.join(&node);
            let keyboard = Found {
                device,
                node,
                names,
            };
            found.push((number, keyboard));
        }
    }
    found.sort_by_key(|(number, _)| *number);
    Ok(found.into_iter().map(|(_, keyboard)| keyboard).collect())
}

/// `None` if it is not a keyboard, or an output of keyrx.
fn names_of_keyboard(device: &Path) -> Option<Vec<String>> {
    let has = |file: &str, bit: usize| {
        let text = std::fs::read_to_string(device.join("capabilities").join(file));
        text.is_ok_and(|text| has_bit(&text, bit))
    };
    let keys = std::fs::read_to_string(device.join("capabilities/key")).ok()?;
    let letters = LETTERS.iter().filter(|k| has_bit(&keys, k.code().into()));
    // Positions cannot be passed on, so a touch screen or tablet that also
    // claims to be a keyboard stays as it is.
    let touches = has("ev", POSITIONS) && has("abs", X_POSITION);
    if !has("ev", KEYS) || letters.count() < ENOUGH_LETTERS || touches {
        return None;
    }
    let names = ["name", "uniq", "phys"].map(|file| {
        let text = std::fs::read_to_string(device.join(file)).unwrap_or_default();
        text.trim().to_owned()
    });
    if names.first().is_some_and(|n| is_output(n)) {
        return None;
    }
    let mut names = names.into_iter();
    let name = names.next().filter(|n| !n.is_empty());
    let name = name.unwrap_or_else(|| "Unknown Device".into());
    let others = names.filter(|n| !n.is_empty());
    Some(std::iter::once(name).chain(others).collect())
}

/// Of any keyrx, the old daemon included. Taking one would be a loop.
fn is_output(name: &str) -> bool {
    name.starts_with(OUTPUT_PREFIX) || name.to_ascii_lowercase().starts_with("keyrx")
}

/// Capabilities are hexadecimal words of a kernel `long`, the last word first.
fn has_bit(text: &str, bit: usize) -> bool {
    let bits = usize::BITS as usize;
    let word = text.split_whitespace().rev().nth(bit / bits);
    let word = word.and_then(|w| usize::from_str_radix(w, 16).ok());
    word.is_some_and(|w| w >> (bit % bits) & 1 == 1)
}

/// The keyboards, for a program that takes none.
///
/// # Errors
///
/// When sysfs cannot be read.
pub fn keyboards() -> Result<Vec<Keyboard>, OsError> {
    let found = find().map_err(|e| OsError(format!("{SYSFS}: {e}")))?;
    let numbered = (0..).map(KeyboardId).zip(found);
    Ok(numbered.map(|(id, f)| f.keyboard(id)).collect())
}

impl Found {
    pub fn keyboard(self, id: KeyboardId) -> Keyboard {
        Keyboard {
            id,
            name: self.names.first().cloned().unwrap_or_default(),
            names: self.names,
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn bitmap(bits: impl Iterator<Item = usize>) -> String {
        let mut words = [0u64; 12];
        for bit in bits {
            *words.get_mut(bit / 64).unwrap() |= 1 << (bit % 64);
        }
        let words = words.iter().rev().map(|w| format!("{w:x}"));
        words.collect::<Vec<_>>().join(" ")
    }

    fn device(sysfs: &Path, node: &str, name: &str, letters: usize, abs: bool) {
        let device = sysfs.join(node).join("device");
        std::fs::create_dir_all(device.join("capabilities")).unwrap();
        let put = |file: &str, text: &str| std::fs::write(device.join(file), text).unwrap();
        put("name", &format!("{name}\n"));
        put("uniq", "\n");
        put("phys", "usb-1/input0\n");
        let keys = LETTERS.iter().take(letters).map(|k| k.code().into());
        put("capabilities/key", &bitmap(keys));
        put("capabilities/ev", if abs { "b" } else { "3" });
        put("capabilities/abs", if abs { "3" } else { "0" });
    }

    #[test]
    fn only_keyboards_and_not_our_own_output() {
        let dir = tempfile::tempdir().unwrap();
        for (node, name, letters, abs) in [
            ("event10", "Late Keyboard", 26, false),
            ("event2", "USB Keyboard", 26, false),
            ("event3", "Power Button", 0, false),
            ("event4", "keyrx-out-123", 26, false),
            ("event5", "Tablet", 26, true),
            ("mouse0", "USB Keyboard", 26, false),
        ] {
            device(dir.path(), node, name, letters, abs);
        }
        let found = find_in(dir.path(), Path::new("/dev/input")).unwrap();
        let nodes: Vec<_> = found.iter().map(|f| f.node.to_str().unwrap()).collect();
        assert_eq!(nodes, ["/dev/input/event2", "/dev/input/event10"]);
        let names = found.first().map(|f| f.names.clone()).unwrap();
        assert_eq!(names, ["USB Keyboard", "usb-1/input0"]);
    }

    #[test]
    fn bits_are_counted_from_the_last_word() {
        assert!(has_bit("1 0", 64));
        assert!(has_bit("8000000000000000", 63));
        assert!(!has_bit("1 0", 0));
        assert!(!has_bit("", 0));
    }
}
