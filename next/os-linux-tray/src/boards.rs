//! The keyboards of this computer, for the picture of their keys.

use std::path::Path;

use keyrx_os_linux::{find, Found};
use keyrx_os_windows_tray::viewer::{Boards, Collect};
use serde_json::{json, Value};

/// From sysfs, which every user may read. No device is opened.
pub struct Mine;

impl Boards for Mine {
    fn devices(&self) -> Value {
        describe(&find().unwrap_or_default())
    }

    /// Only the service may read keys, and a page does not say which keyboard a
    /// key is from.
    fn collect(&self) -> Option<Collect> {
        None
    }
}

/// The same for the same text on every computer and in every version (FNV-1a):
/// it is kept in a file.
fn number(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |sum, byte| {
        (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// `handle` is the place in sysfs, which is never used twice; `id` is what
/// stays when the keyboard is plugged in again at the same place.
fn describe(found: &[Found]) -> Value {
    let described = found.iter().map(|keyboard| {
        let part = |file: &str| {
            let file = Path::new(&keyboard.device).join("device/id").join(file);
            let text = std::fs::read_to_string(file).unwrap_or_default();
            text.trim().to_ascii_uppercase()
        };
        let (vendor, product) = (part("vendor"), part("product"));
        let name = keyboard.names.first().cloned().unwrap_or_default();
        let known_by = format!("{vendor}:{product}:{}", keyboard.names.join("\n"));
        json!({
            "id": format!("{:016x}", number(&known_by)),
            "label": format!("{name} VID_{vendor} PID_{product}"),
            "handle": keyboard.device,
        })
    });
    described.collect()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]
    use super::*;

    #[test]
    fn a_keyboard_keeps_its_id_but_not_its_handle_when_plugged_in_again() {
        let dir = tempfile::tempdir().unwrap();
        let found = |event: &str, names: &[&str]| {
            let device = dir.path().join(event);
            let id = device.join("device/id");
            std::fs::create_dir_all(&id).unwrap();
            std::fs::write(id.join("vendor"), "04ca\n").unwrap();
            std::fs::write(id.join("product"), "00be\n").unwrap();
            Found {
                device,
                node: "/dev/input/event0".into(),
                names: names.iter().map(|&n| n.into()).collect(),
            }
        };
        let list = describe(&[
            found("event3", &["JIS", "usb-1/input0"]),
            found("event9", &["JIS", "usb-1/input0"]),
            found("event4", &["JIS", "usb-2/input0"]),
        ]);
        assert_eq!(list[0]["label"], "JIS VID_04CA PID_00BE");
        assert_eq!(list[0]["id"], list[1]["id"]);
        assert_ne!(list[0]["handle"], list[1]["handle"]);
        assert_ne!(list[0]["id"], list[2]["id"]);
        assert_eq!(list[0]["id"].as_str().map(str::len), Some(16));
        assert_eq!(number("a"), 0xaf63_dc4c_8601_ec8c);
    }
}
