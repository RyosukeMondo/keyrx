//! Drives the whole program except Windows itself, and looks for keys in all
//! that it shows, writes or says.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use keyrx_os_windows_probe::code::Stroke;
use keyrx_os_windows_probe::guide::{Guide, Page, HARD_LIMIT};
use keyrx_os_windows_probe::record::{Bus, Record};
use keyrx_os_windows_probe::step::STEPS;
use keyrx_os_windows_probe::{file, result, Micros};

/// Two views of one stroke.
struct Typed {
    at: Micros,
    scan: u16,
    down: bool,
    raw_after: Option<Micros>,
}

/// Runs all steps as the window does; gives back all text there is.
fn everything_told(keys: &[u16]) -> String {
    let mut told = String::new();
    let (mut guide, mut record) = (Guide::default(), Record::default());
    record.keyboards = vec![Bus::Usb, Bus::Bluetooth];
    guide.next(0);
    let mut typed = 0;
    let mut now = 0;
    let mut next_key = 0;
    while guide.measures() && now < HARD_LIMIT {
        now += 100_000;
        let strokes = guide.step().map_or(0, |s| record.tallies[s].strokes);
        guide.tick(now, strokes);
        if let (Some(step), true) = (guide.step(), now >= next_key) {
            // Uneven, so a leak of the times would show too.
            next_key = now + 100_000 * (1 + typed as u64 % 3);
            let scan = keys[typed % keys.len()];
            for (at, down) in [(now, true), (now + 40_000, false)] {
                let raw_after = (typed % 7 != 6).then_some(300 + 900 * (typed as u64 % 13));
                stroke(
                    &mut record,
                    step,
                    &Typed {
                        at,
                        scan,
                        down,
                        raw_after,
                    },
                );
            }
            typed += 1;
        }
        let screen = guide.screen(now, strokes, "");
        told.push_str(&format!("{screen:?}{:?}", guide.page()));
    }
    assert_eq!(guide.page(), Page::Done);
    assert!(typed > 100);
    record.forget(now + 1_000_000);

    let text = result::text(&record);
    let dir = std::env::temp_dir().join(format!("keyrx-told-{}-{}", std::process::id(), keys[0]));
    std::fs::create_dir(&dir).unwrap();
    let path = file::save(&dir, &text).unwrap();
    let written = std::fs::read(&path).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let error = file::save(&dir, &text).unwrap_err();
    assert!(written.ends_with(text.as_bytes()));
    told.push_str(&format!("{text}{:?}{:?}", record.tallies, error.kind()));
    told.push_str(result::verdict(&record).sentence());
    told
}

fn stroke(record: &mut Record, step: usize, t: &Typed) {
    let hook = Stroke::from_hook(t.scan.into(), false, t.down).unwrap();
    let raw = Stroke::from_raw(t.scan, false, false, t.down).unwrap();
    record.hook(t.at, step, hook);
    if let Some(after) = t.raw_after {
        record.raw(t.at + after, raw, usize::from(t.at % 200_000 < 100_000));
    }
}

/// Numbers that no count, time or limit of the program happens to have.
const DISTINCT: [u16; 5] = [187, 211, 223, 239, 251];

#[test]
fn the_number_of_a_key_is_nowhere() {
    let told = everything_told(&DISTINCT).to_lowercase();
    assert!(told.len() > 10_000);
    let numbers: Vec<&str> = told
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    for scan in DISTINCT {
        for form in [
            format!("{scan}"),
            format!("{scan:x}"),
            format!("0x{scan:x}"),
        ] {
            assert!(!numbers.contains(&form.as_str()), "{form}");
        }
    }
}

#[test]
fn two_texts_with_the_same_timing_tell_the_same() {
    // All keys equal, all different, and with the keys of the way out.
    let one = everything_told(&[30]);
    let other = everything_told(&[16, 17, 18, 44, 57, 28, 14]);
    let special = everything_told(&[0x1d, 0x2b, 0x38, 0x3a, 0x45]);
    assert!(one == other, "the text shows");
    assert!(one == special, "special keys show");
}

/// The result has no time of a stroke, only groups of delays.
#[test]
fn typing_slower_does_not_change_the_result() {
    let of = |gap: Micros| {
        let mut record = Record::default();
        for n in 0..101 {
            for step in 0..STEPS.len() {
                let at = (n * STEPS.len() as u64 + step as u64) * gap;
                stroke(
                    &mut record,
                    step,
                    &Typed {
                        at,
                        scan: 30,
                        down: true,
                        raw_after: Some(12_000),
                    },
                );
            }
        }
        result::text(&record)
    };
    // `stroke` picks the keyboard by time; both gaps are odd multiples.
    assert_eq!(of(200_000), of(1_000_000));
}

/// Several strokes wait for their other view at once.
#[test]
fn fast_typing_does_not_show_which_keys_are_equal() {
    let of = |keys: &[u16]| {
        let mut record = Record::default();
        let mut raws = std::collections::VecDeque::new();
        for n in 0..300 {
            let at = n as Micros * 5_000;
            while raws.front().is_some_and(|(due, _)| *due <= at) {
                let (due, scan) = raws.pop_front().unwrap();
                let raw = Stroke::from_raw(scan, false, false, true).unwrap();
                record.raw(due, raw, 0);
            }
            let scan = keys[n % keys.len()];
            let hook = Stroke::from_hook(scan.into(), false, true).unwrap();
            record.hook(at, n % 2, hook);
            raws.push_back((at + 12_000, scan));
        }
        result::text(&record)
    };
    let one = of(&[30]);
    assert!(one.contains("10 ~ 20: 14"));
    assert!(one == of(&[16, 17, 18, 44, 57, 28, 14]));
}
