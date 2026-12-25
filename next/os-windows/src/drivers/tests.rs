#![allow(clippy::unwrap_used)]

use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};

use super::*;

const QUICK: Patience = Patience {
    calm: Duration::from_millis(1),
    again: Duration::from_millis(1),
    at_most: Duration::from_millis(4),
};

/// Gives one answer after the other, and the last one for ever. Counts.
struct Script {
    answers: Mutex<Vec<Theirs>>,
    asked: Arc<Mutex<u32>>,
}

impl Script {
    fn new(answers: &[Theirs]) -> Self {
        let answers = Mutex::new(answers.iter().rev().cloned().collect());
        let asked = Arc::default();
        Self { answers, asked }
    }
}

impl Drivers for Script {
    fn theirs(&self) -> Theirs {
        *self.asked.lock().unwrap() += 1;
        let mut answers = self.answers.lock().unwrap();
        if answers.len() > 1 {
            return answers.pop().unwrap();
        }
        answers.last().cloned().unwrap()
    }

    fn ours(&self) -> Vec<(u32, String)> {
        Vec::new()
    }

    fn plugged(&self) -> Vec<Plugged> {
        Vec::new()
    }
}

fn answer(number: u16) -> Theirs {
    let mut bytes = vec![1, 0, 0, 0];
    bytes.extend((u32::from(number) << 16).to_le_bytes());
    bytes.extend([0; 8]);
    bytes.extend([b'K', 0]);
    bytes.resize(4 + 528, 0);
    Theirs::Answer(bytes)
}

#[test]
fn without_a_driver_it_asks_once_and_then_only_after_news() {
    let script = Script::new(&[Theirs::NotThere]);
    let (news, changed) = channel();
    let asked = Arc::clone(&script.asked);
    let mut said = Vec::new();
    std::thread::scope(|scope| {
        scope.spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            assert_eq!(*asked.lock().unwrap(), 1);
            news.send(()).unwrap();
            std::thread::sleep(Duration::from_millis(50));
            drop(news);
        });
        keep_asking(&script, &changed, QUICK, |seen| said.push(seen));
    });
    assert_eq!(*script.asked.lock().unwrap(), 2);
    assert_eq!(said, [Seen::default()], "the same is not said again");
}

#[test]
fn a_keyboard_without_a_number_is_asked_for_again() {
    let script = Script::new(&[answer(0), answer(0), answer(7)]);
    let (news, changed) = channel();
    let mut said = Vec::new();
    std::thread::scope(|scope| {
        scope.spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            drop(news);
        });
        keep_asking(&script, &changed, QUICK, |seen| said.push(seen));
    });
    let numbers = |seen: &Seen| seen.marked.iter().map(|m| m.number).collect::<Vec<_>>();
    let numbers: Vec<_> = said.iter().map(numbers).collect();
    assert_eq!(numbers, [vec![], vec![7]]);
    assert_eq!(*script.asked.lock().unwrap(), 3, "and then no more");
}

#[test]
fn many_changes_in_a_row_are_one_question() {
    let script = Script::new(&[Theirs::NotThere]);
    let (news, changed) = channel();
    for _ in 0..5 {
        news.send(()).unwrap();
    }
    drop(news);
    keep_asking(&script, &changed, QUICK, |_| {});
    assert_eq!(*script.asked.lock().unwrap(), 2);
}

#[test]
fn the_name_of_a_hub_is_not_the_name_of_a_keyboard() {
    let keyboard = r"HID\VID_04D9&PID_A02A&MI_00\7&AAAA&0&0000";
    assert!(same_device(keyboard, r"USB\VID_04D9&PID_A02A\5&1&0&3"));
    assert!(same_device(keyboard, r"usb\vid_04d9&pid_a02a&mi_00\6&1"));
    for other in [
        r"USB\VID_04D9&PID_A02B\5",
        r"USB\ROOT_HUB30\4&1",
        "",
        "VID_04",
    ] {
        assert!(!same_device(keyboard, other), "{other}");
    }
    assert!(!same_device(r"ACPI\PNP0303\4", r"ACPI\PNP0A08\0"));
}
