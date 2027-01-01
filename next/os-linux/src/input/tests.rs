//! A keyboard is given back while somebody types on it, seen from inside.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use evdev::uinput::{VirtualDevice, VirtualDeviceBuilder};
use evdev::{AttributeSet, Key};
use keyrx_host::fake::Limit;

use super::*;
use crate::find::find;
use crate::node::is_loss;

mod hands;

/// Harmless on the computer the test runs on.
const KEYS: std::ops::RangeInclusive<u16> = 183..=187; // F13 to F17
/// The letters make it a keyboard; none is pressed.
const LETTERS: std::ops::RangeInclusive<u16> = 1..=60;

/// Open files between the reader and the witness. The kernel hands an event to
/// one after the other, so with many the time between them is long.
const BETWEEN: usize = 700;
const ROUNDS: u32 = 100;

/// Microseconds that [`held_up`] takes.
static HELD_UP: AtomicU64 = AtomicU64::new(0);

pub fn held_up() {
    let time = HELD_UP.load(Ordering::Relaxed);
    if time > 0 {
        std::thread::sleep(Duration::from_micros(time));
    }
}

/// Somebody waits with a key until the keyboard was given back, and this many
/// microseconds later it is read for the last time. 0: nobody does.
static KEY_THEN: AtomicU64 = AtomicU64::new(0);
static NOW: AtomicBool = AtomicBool::new(false);

pub fn at(moment: Moment) {
    hands::at(moment);
    if moment != Moment::Returned {
        return;
    }
    let time = KEY_THEN.load(Ordering::Relaxed);
    if time > 0 {
        NOW.store(true, Ordering::Release);
        let until = Instant::now() + Duration::from_micros(time);
        while Instant::now() < until {}
    }
}

/// Whether the kernel threw something away since this was asked.
static LOSS: AtomicBool = AtomicBool::new(false);
// An overflow later in either queue does not imply the timestamp fallback.
// Record the exact branch of missed_before_return, without logging keys.
static BY_TIME: AtomicBool = AtomicBool::new(false);

pub fn look_at(mine: &[InputEvent], theirs: &[InputEvent]) {
    let any = mine.iter().chain(theirs).any(is_loss);
    LOSS.fetch_or(any, Ordering::Relaxed);
    BY_TIME.fetch_or(theirs.first().is_some_and(is_loss), Ordering::Relaxed);
}

type Said = (Micros, u16, i32);

fn keys<'a>(events: impl Iterator<Item = &'a InputEvent>) -> Vec<Said> {
    let said = |e: &InputEvent| (clock::stamp(e.timestamp()), e.code(), e.value());
    events.filter(|e| is_key(e)).map(said).collect()
}

fn read_keys(raws: &[(Micros, Raw)]) -> Vec<Said> {
    let key = |(at, raw): &(Micros, Raw)| match raw {
        Raw::Key { code, value } => Some((*at, *code, *value)),
        _ => None,
    };
    raws.iter().filter_map(key).collect()
}

struct Desk {
    path: std::path::PathBuf,
    keyboard: VirtualDevice,
    input: Input,
    between: Vec<Node>,
    others: Node,
    /// A second one would share the switches above and need too many files. Goes last.
    _alone: MutexGuard<'static, ()>,
}

/// What came of one hand-over.
struct Round {
    typed: usize,
    read: Vec<Said>,
    last: Vec<Said>,
    theirs: Vec<Said>,
    /// The other program was too slow and does not know all it was given.
    unsure: bool,
}

impl Desk {
    fn new() -> Self {
        static ONE: Mutex<()> = Mutex::new(());
        let alone = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let name = format!("kx-{}-far-{}", std::process::id(), clock::now());
        let keys: AttributeSet<Key> = KEYS.chain(LETTERS).map(Key::new).collect();
        let device = VirtualDeviceBuilder::new().unwrap().name(&name);
        let keyboard = device.with_keys(&keys).unwrap().build().unwrap();
        std::thread::sleep(Duration::from_millis(500));
        let found = find()
            .unwrap()
            .into_iter()
            .find(|f| f.names.contains(&name));
        let path = found.expect("the pretend keyboard").node;
        let open = || Node::open(&path).unwrap();
        let device = open();
        let between = (0..BETWEEN).map(|_| open()).collect();
        let input = Input {
            id: KeyboardId(0),
            device,
            witness: open(),
            taken: false,
            try_again: false,
            early: Vec::new(),
            sync: Sync::default(),
            checked: 0,
            stuck: Vec::new(),
            mute: false,
        };
        let others = open();
        Self {
            path,
            keyboard,
            input,
            between,
            others,
            _alone: alone,
        }
    }

    /// Somebody types as fast as the computer can while the keyboard goes back.
    fn hand_over(&mut self, after: Duration) -> Round {
        // Between two keys: nobody types yet.
        assert!(matches!(self.input.take(&self.path).unwrap(), Grab::Yes));
        let (done, all) = (AtomicBool::new(false), AtomicBool::new(false));
        let (keyboard, others) = (&mut self.keyboard, &mut self.others);
        let (mut read, mut last) = (Vec::new(), Vec::new());
        let (typed, theirs) = std::thread::scope(|scope| {
            let types = scope.spawn(|| {
                let mut typed = 0;
                for code in KEYS.cycle() {
                    for value in [1, 0] {
                        let key = InputEvent::new(evdev::EventType::KEY, code, value);
                        keyboard.emit(&[key]).unwrap();
                        typed += 1;
                    }
                    if done.load(Ordering::Acquire) {
                        return typed;
                    }
                }
                typed
            });
            let reads = scope.spawn(|| {
                let mut theirs = Vec::new();
                while !all.load(Ordering::Acquire) {
                    others.read_all(&mut theirs).unwrap();
                }
                others.settle();
                others.read_all(&mut theirs).unwrap();
                theirs
            });
            let until = Instant::now() + after;
            while Instant::now() < until {
                self.input.read(clock::now(), &mut read).unwrap();
            }
            self.input.let_go(&mut last);
            done.store(true, Ordering::Release);
            let typed = types.join().unwrap();
            all.store(true, Ordering::Release);
            (typed, reads.join().unwrap())
        });
        // Their queues would be full.
        for file in &mut self.between {
            file.read_all(&mut Vec::new()).unwrap();
        }
        Round {
            typed,
            read: read_keys(&read),
            last: read_keys(&last),
            unsure: theirs.iter().any(is_loss),
            theirs: keys(theirs.iter()),
        }
    }
}

/// What others got may not be typed once more, and what nobody got may not be
/// lost: the reader and the witness have to agree on the moment of the change.
///
/// Also when this process is stopped between the two for longer than the
/// kernel can keep what is typed. Then the witness does not know everything.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh keyrx_os_linux"]
fn no_key_is_doubled_when_the_witness_is_far_behind() {
    let _limit = Limit::new();
    let mut desk = Desk::new();
    let number = std::env::var("ROUNDS").unwrap_or_default();
    let rounds: u32 = number.parse().unwrap_or(ROUNDS);
    let all: Vec<_> = [0, 300, 1_000, 3_000]
        .map(|held_up| (held_up, many(&mut desk, held_up, rounds)))
        .into();
    for (held_up, sum) in &all {
        println!("held up {held_up} us: {sum:?}");
    }
    for (held_up, sum) in all {
        assert_eq!(sum.twice, 0, "held up {held_up} us");
        assert_eq!(sum.lost, 0, "held up {held_up} us");
        // Only the time tells then, and a key can have the time before our
        // question and yet reach the others: one at most, and rarely.
        let rarely = usize::try_from(rounds / 50).unwrap();
        assert!(sum.twice_in_overflows <= rarely, "held up {held_up} us");
        assert!(sum.left > rounds / 5, "never in the middle of typing");
    }
}

/// One key is on its way to all files in the moment of the last look: the reader
/// has it, and the witness not yet.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh keyrx_os_linux"]
fn a_key_that_is_on_its_way_to_the_others_is_not_typed() {
    let _limit = Limit::new();
    let mut desk = Desk::new();
    let (mut twice, mut nobody) = (0, 0);
    for round in 0..200 {
        assert!(matches!(desk.input.take(&desk.path).unwrap(), Grab::Yes));
        NOW.store(false, Ordering::Release);
        KEY_THEN.store(5 + round % 20 * 4, Ordering::Relaxed);
        let (keyboard, input) = (&mut desk.keyboard, &mut desk.input);
        let mut last = Vec::new();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                while !NOW.load(Ordering::Acquire) {
                    std::hint::spin_loop();
                }
                let key = |value| InputEvent::new(evdev::EventType::KEY, *KEYS.start(), value);
                keyboard.emit(&[key(1)]).unwrap();
                keyboard.emit(&[key(0)]).unwrap();
            });
            input.let_go(&mut last);
        });
        KEY_THEN.store(0, Ordering::Relaxed);
        let mut theirs = Vec::new();
        desk.others.settle();
        desk.others.read_all(&mut theirs).unwrap();
        nobody += u32::from(keys(theirs.iter()).len() != 2);
        twice += read_keys(&last).len();
        for file in &mut desk.between {
            file.read_all(&mut Vec::new()).unwrap();
        }
    }
    println!("typed again: {twice} of 400; missing for the others: {nobody}");
    assert_eq!((twice, nobody), (0, 0));
}

/// What came of many hand-overs.
#[derive(Debug, Default)]
struct Sum {
    /// This often something was not read yet.
    left: u32,
    /// Keys that others got and that were typed again, and in how many rounds.
    twice: usize,
    rounds_with_twice: u32,
    /// Keys that nobody got although the kernel kept everything.
    lost: usize,
    /// The kernel had to throw something away in so many rounds, and so many
    /// keys came to nobody then.
    overflows: u32,
    lost_in_overflows: usize,
    twice_in_overflows: usize,
    timestamp_rounds: u32,
    twice_by_time: usize,
    twice_by_overlap: usize,
    twice_already_read: usize,
    worst_round: usize,
    /// The other program was too slow itself, so nothing can be said.
    not_known: u32,
}

fn many(desk: &mut Desk, held_up: u64, rounds: u32) -> Sum {
    HELD_UP.store(held_up, Ordering::Relaxed);
    let mut sum = Sum::default();
    LOSS.store(false, Ordering::Relaxed);
    BY_TIME.store(false, Ordering::Relaxed);
    for round in 0..rounds {
        let r = desk.hand_over(Duration::from_micros(u64::from(300 + round % 7 * 50)));
        let overflow = LOSS.swap(false, Ordering::Relaxed);
        sum.left += u32::from(!r.last.is_empty());
        sum.overflows += u32::from(overflow);
        let twice_seen = |k: &&Said| r.theirs.contains(k) || r.read.contains(k);
        let twice = r.last.iter().filter(twice_seen).count();
        let fallback = BY_TIME.swap(false, Ordering::Relaxed);
        sum.timestamp_rounds += u32::from(fallback);
        sum.worst_round = sum.worst_round.max(twice);
        for key in r.last.iter().filter(twice_seen) {
            if r.read.contains(key) {
                sum.twice_already_read += 1;
            } else if fallback {
                sum.twice_by_time += 1;
            } else {
                sum.twice_by_overlap += 1;
            }
        }
        if overflow {
            sum.twice_in_overflows += twice;
        } else {
            sum.twice += twice;
        }
        sum.rounds_with_twice += u32::from(twice > 0);
        if r.unsure {
            sum.not_known += 1;
            continue;
        }
        let got = r.read.len() + r.last.len() + r.theirs.len() - twice;
        let lost = r.typed.saturating_sub(got);
        if overflow {
            sum.lost_in_overflows += lost;
        } else {
            sum.lost += lost;
        }
    }
    HELD_UP.store(0, Ordering::Relaxed);
    sum
}
