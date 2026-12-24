//! Drives the whole program except Windows itself, and looks for keys in all
//! that it shows, writes, says or puts into the shared memory.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::collections::VecDeque;

use keyrx_os_windows_probe::board::{Board, Bus};
use keyrx_os_windows_probe::code::Stroke;
use keyrx_os_windows_probe::counts::Cell;
use keyrx_os_windows_probe::guide::{Guide, Page, View, HARD_LIMIT};
use keyrx_os_windows_probe::record::Record;
use keyrx_os_windows_probe::result::Outcome;
use keyrx_os_windows_probe::text::screen;
use keyrx_os_windows_probe::{file, Micros};

/// Both processes, as the Windows part joins them.
#[derive(Default)]
struct Both {
    board: Board,
    record: Record,
    told: String,
}

impl Both {
    fn hook(&mut self, at: Micros, phase: usize, scan: u16, down: bool) {
        let stroke = Stroke::from_hook(scan.into(), false, down).unwrap();
        self.board.count(phase, Cell::Called);
        self.record.hook(&self.board, at, phase, stroke);
    }

    fn raw(&mut self, at: Micros, phase: usize, scan: u16, down: bool) {
        let stroke = Stroke::from_raw(scan, false, false, down).unwrap();
        self.board.count(phase, Cell::Raw);
        self.board.count(phase, Cell::RawOf(phase % 2));
        self.record.raw(&self.board, at, stroke);
    }

    /// All that is in the shared memory and on the screen at this moment.
    fn look(&mut self, guide: &Guide, view: &View, now: Micros) {
        let numbers = self.board.all_numbers();
        let screen = screen(guide, view, now, "", "");
        self.told.push_str(&format!("{numbers:?}{screen:?}"));
    }
}

/// Runs the check and all steps; gives back all there is.
fn everything_told(keys: &[u16]) -> String {
    let mut both = Both::default();
    both.board.found(0, Bus::Usb);
    both.board.found(1, Bus::Bluetooth);
    let mut guide = Guide::default();
    let mut view = View {
        front: true,
        ..View::default()
    };
    let (mut now, mut typed, mut next_key) = (0, 0, 0);
    guide.next(0, &view);
    while guide.measures() && now < HARD_LIMIT {
        now += 100_000;
        view.counts = both.board.counts();
        guide.tick(now, &view);
        if guide.page() == Page::Ready {
            guide.next(now, &view);
        }
        both.board.set_phase(guide.phase());
        if let (Some(phase), true) = (guide.phase(), now >= next_key) {
            // Uneven, so a leak of the times would show too.
            next_key = now + 100_000 * (1 + typed as u64 % 3);
            let scan = keys[typed % keys.len()];
            for (at, down) in [(now, true), (now + 40_000, false)] {
                both.hook(at, phase, scan, down);
                if typed % 7 != 6 {
                    both.raw(at + 300 + 900 * (typed as u64 % 13), phase, scan, down);
                }
            }
            typed += 1;
        }
        both.look(&guide, &view, now);
    }
    assert_eq!(guide.page(), Page::Done);
    assert!(typed > 100);
    both.record.forget(&both.board, now + 1_000_000);

    let outcome = Outcome {
        counts: both.board.counts(),
        buses: both.board.keyboards(),
        keyboards: guide.keyboards(),
        ..Outcome::default()
    };
    let mut told = both.told;
    told.push_str(&outcome.sentence());
    for finished in [true, false] {
        told.push_str(&written(&outcome.text(finished), keys[0]));
    }
    told
}

/// The bytes of a file, and the words of the error if it cannot be written.
fn written(text: &str, key: u16) -> String {
    let dir = std::env::temp_dir().join(format!("keyrx-told-{}-{key}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let path = file::save(&dir, file::RESULT, text).unwrap();
    let bytes = std::fs::read_to_string(&path).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let error = file::save(&dir, file::RESULT, text).unwrap_err();
    assert!(bytes.ends_with(text));
    format!("{bytes}{error:?}")
}

/// The same run with other keys tells the same, so nothing comes from a key.
#[test]
fn the_number_of_a_key_is_nowhere() {
    let one = everything_told(&[187, 211, 223, 239, 251]);
    assert!(one.len() > 10_000);
    assert!(one == everything_told(&[188, 212, 224, 240, 252]));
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
        let mut both = Both::default();
        for n in 0..400 {
            let phase = n % 4;
            both.hook(n as u64 * gap, phase, 30, true);
            both.raw(n as u64 * gap + 12_000, phase, 30, true);
        }
        both.board.all_numbers()
    };
    assert_eq!(of(200_000), of(1_000_000));
}

/// Several strokes wait for their other view at once.
#[test]
fn fast_typing_does_not_show_which_keys_are_equal() {
    let of = |keys: &[u16]| {
        let mut both = Both::default();
        let mut raws = VecDeque::<(Micros, usize, u16)>::new();
        for n in 0..300 {
            let at = n as Micros * 5_000;
            while raws.front().is_some_and(|(due, ..)| *due <= at) {
                let (due, phase, scan) = raws.pop_front().unwrap();
                both.raw(due, phase, scan, true);
            }
            let (phase, scan) = (2 + n % 2, keys[n % keys.len()]);
            both.hook(at, phase, scan, true);
            raws.push_back((at + 12_000, phase, scan));
        }
        assert!(both.board.counts()[2].matched() > 140);
        both.board.all_numbers()
    };
    assert_eq!(of(&[30]), of(&[16, 17, 18, 44, 57, 28, 14]));
}
