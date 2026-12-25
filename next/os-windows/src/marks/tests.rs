#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use super::theirs::{number_of, read, Listed, ANSWER};
use super::*;

/// The same lines hold the driver to its side.
const OURS: &str = include_str!("../../../windows-driver/test/mark-vectors.list");
const THEIRS: &str = include_str!("theirs-vectors.list");

fn number(word: &str) -> u64 {
    let hex = word.strip_prefix("0x");
    let read = hex.map(|hex| u64::from_str_radix(hex, 16));
    read.unwrap_or_else(|| word.parse()).unwrap()
}

/// The lines `read EXTRA NUMBER`.
fn reads(list: &str) -> Vec<(usize, u16)> {
    let words = list.lines().map(|l| l.split_whitespace().collect());
    let reads = words.filter(|w: &Vec<_>| w.first() == Some(&"read"));
    let pair = |w: Vec<&str>| (number(w[1]) as usize, number(w[2]) as u16);
    reads.map(pair).collect()
}

fn marked(by: Driver, number: u16) -> Marked {
    let names = vec![format!("{number:#x}")];
    Marked { by, number, names }
}

/// A list with every number that the lines expect, so an answer cannot come
/// from a number that is only missing.
fn holds(list: &str, by: Driver) {
    let lines = reads(list);
    let expected = lines.iter().map(|l| l.1).filter(|n| *n != 0);
    let numbers: std::collections::BTreeSet<u16> = expected.collect();
    let all: Vec<_> = numbers.iter().map(|n| marked(by, *n)).collect();
    assert!(lines.len() > 9 && all.len() > 1);
    for (extra, expected) in lines {
        let found = match from(extra, false, &all) {
            From::Keyboard(at) => all[at].number,
            _ => 0,
        };
        assert_eq!(found, expected, "{extra:#x}");
        assert_eq!(from(extra, true, &all), From::NoMark, "a sent key");
    }
}

#[test]
fn both_marks_are_read_as_their_tables_say() {
    holds(OURS, Driver::Ours);
    holds(THEIRS, Driver::KbdAddId);
}

#[test]
fn our_tag_is_no_proof_when_only_the_other_driver_is_there() {
    let theirs = marked(Driver::KbdAddId, 0x4B58);
    let ours = marked(Driver::Ours, 7);
    let value = 0x4B58_0007;
    assert_eq!(from(value, false, &[]), From::NoMark, "nobody marks");
    assert_eq!(
        from(value, false, std::slice::from_ref(&theirs)),
        From::Keyboard(0)
    );
    assert_eq!(
        from(value, false, &[theirs.clone(), ours]),
        From::Keyboard(1)
    );
    assert_eq!(from(0x4B58_0008, false, &[theirs]), From::Keyboard(0));
}

#[test]
fn two_keyboards_with_one_number_are_not_told_apart() {
    let one = marked(Driver::KbdAddId, 5);
    let list = [one.clone(), marked(Driver::KbdAddId, 6), one];
    assert_eq!(from(0x5_0000, false, &list), From::NotSure);
    assert_eq!(from(0x6_0000, false, &list), From::Keyboard(1));
}

/// As the table describes it, written down byte by byte.
fn answer(entries: &[(u32, u32, u32, &str)]) -> Vec<u8> {
    let mut bytes = (entries.len() as u32).to_le_bytes().to_vec();
    for (number, has, on, id) in entries {
        for value in [number, has, on] {
            bytes.extend(value.to_le_bytes());
        }
        let mut letters: Vec<u16> = id.encode_utf16().collect();
        letters.resize(256, 0);
        bytes.extend(letters.iter().flat_map(|l| l.to_le_bytes()));
        bytes.extend(1u32.to_le_bytes());
    }
    bytes
}

#[test]
fn their_list_is_read_strictly() {
    let id = r"HID\VID_046D&PID_C31C";
    let good = answer(&[(0x9001_0000, 1, 0, id), (0, 1, 1, "ACPI\\PNP0303")]);
    assert_eq!(good.len(), 4 + 2 * 528);
    let listed = |number, id: &str, changes_keys| Listed {
        number,
        hardware_id: id.into(),
        changes_keys,
    };
    let expected = [
        listed(Some(0x9001), id, false),
        listed(None, "ACPI\\PNP0303", true),
    ];
    assert_eq!(read(&good).unwrap(), expected);
    assert_eq!(read(&answer(&[])), Some(Vec::new()));
    assert_eq!(read(&good[..good.len() - 1]), None, "too short");
    assert_eq!(read(&[&good[..], &[0]].concat()), None, "too long");
    assert_eq!(read(&[]), None);
    assert_eq!(read(&u32::MAX.to_le_bytes()), None);
    assert_eq!(read(&answer(&[(0x9001_0001, 0, 0, id)])), None);
    assert_eq!(read(&answer(&[(1 << 16, 0, 0, &"x".repeat(256))])), None);
    assert!(ANSWER > good.len());
}

/// Counted with another program (Python) from the same description.
#[test]
fn the_number_of_a_path() {
    assert_eq!(number_of(""), 0x9DC5);
    assert_eq!(number_of("A"), 0x8324);
    let usb = r"HID\VID_046D&PID_C31C&MI_00\7&1A2B3C4D&0&0000";
    assert_eq!(number_of(usb), 0x3DF8);
    assert_eq!(number_of(r"ACPI\PNP0303\4&12AB34CD&0"), 0x8474);
}
