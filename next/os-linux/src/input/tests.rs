//! A keyboard is given back while somebody types on it, seen from inside.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use evdev::uinput::VirtualDeviceBuilder;
use evdev::{AttributeSet, Key};
use keyrx_host::fake::Limit;

use super::*;
use crate::find::find;

/// Harmless on the computer the test runs on.
const KEYS: std::ops::RangeInclusive<u16> = 183..=187; // F13 to F17
/// The letters make it a keyboard; none is pressed.
const LETTERS: std::ops::RangeInclusive<u16> = 1..=60;

/// Open files between the reader and the witness. The kernel hands an event to
/// one after the other, so with many the time between them is long.
const BETWEEN: usize = 700;

/// What others got may not be typed once more, and what nobody got may not be
/// lost: the reader and the witness have to stand at the same event.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh keyrx_os_linux"]
fn no_key_is_doubled_when_the_witness_is_far_behind() {
    let _limit = Limit::new();
    let name = format!("kx-{}-far", std::process::id());
    let keys: AttributeSet<Key> = KEYS.chain(LETTERS).map(Key::new).collect();
    let device = VirtualDeviceBuilder::new().unwrap().name(&name);
    let mut keyboard = device.with_keys(&keys).unwrap().build().unwrap();
    std::thread::sleep(Duration::from_millis(500));
    let found = find()
        .unwrap()
        .into_iter()
        .find(|f| f.names.contains(&name));
    let path = found.expect("the pretend keyboard").node;

    let device = Node::open(&path).unwrap();
    let mut between: Vec<Node> = (0..BETWEEN).map(|_| Node::open(&path).unwrap()).collect();
    let mut input = Input {
        id: KeyboardId(0),
        device,
        witness: Node::open(&path).unwrap(),
        taken: false,
        try_again: false,
        early: Vec::new(),
        sync: Sync::default(),
        checked: 0,
    };
    let mut others = between.pop().unwrap();
    let (mut handovers, mut doubled) = (0, Vec::<(Micros, Raw)>::new());
    for round in 0..400 {
        // Between two keys: nobody types yet.
        assert!(matches!(input.take(&path).unwrap(), Grab::Yes));
        let done = AtomicBool::new(false);
        let (mut last, mut read) = (Vec::new(), Vec::new());
        std::thread::scope(|scope| {
            let types = scope.spawn(|| {
                for code in KEYS.cycle() {
                    for value in [1, 0] {
                        let key = InputEvent::new(evdev::EventType::KEY, code, value);
                        keyboard.emit(&[key]).unwrap();
                    }
                    if done.load(Ordering::Acquire) {
                        break;
                    }
                }
            });
            std::thread::sleep(Duration::from_micros(300 + round % 7 * 50));
            input.read(clock::now(), &mut read).unwrap();
            input.let_go(&mut last);
            done.store(true, Ordering::Release);
            types.join().unwrap();
        });
        handovers += usize::from(!last.is_empty());
        let mut theirs = Vec::new();
        others.read_all(&mut theirs).unwrap();
        let theirs = theirs.iter().filter(|e| is_key(e));
        let theirs: Vec<_> = theirs
            .map(|e| (clock::stamp(e.timestamp()), e.code(), e.value()))
            .collect();
        doubled.extend(last.iter().filter(|(at, raw)| {
            matches!(raw, Raw::Key { code, value } if theirs.contains(&(*at, *code, *value)))
        }));
        // Their queues would be full.
        for file in &mut between {
            file.read_all(&mut Vec::new()).unwrap();
        }
    }
    println!(
        "{handovers} of 400 times something was left; doubled: {}",
        doubled.len()
    );
    assert!(handovers > 100, "it was never in the middle of typing");
    assert!(doubled.is_empty(), "{doubled:?}");
}
