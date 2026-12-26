//! Somebody types in the very moments in which a keyboard changes hands, and no
//! key stays down for the other programs.

#![allow(clippy::panic)]

use std::sync::PoisonError;

use nix::sys::stat::{makedev, mknod, stat, Mode, SFlag};
use nix::unistd::{seteuid, Uid};

use super::*;

mod later;

const K: u16 = *KEYS.start();
const L: u16 = K + 1;

/// What somebody types when: `(moment, how often it came before, keys)`.
type Script = &'static [(Moment, usize, &'static [(u16, i32)])];

/// Types what is written for each moment. Gone when nobody plays.
static PLAY: Mutex<Option<Play>> = Mutex::new(None);

struct Play {
    script: Script,
    past: Vec<Moment>,
    keyboard: VirtualDevice,
}

pub fn at(moment: Moment) {
    let mut play = PLAY.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(play) = play.as_mut() else {
        return;
    };
    let before = play.past.iter().filter(|m| **m == moment).count();
    play.past.push(moment);
    for (when, nth, keys) in play.script {
        if (*when, *nth) == (moment, before) {
            for (code, value) in *keys {
                let key = InputEvent::new(evdev::EventType::KEY, *code, *value);
                play.keyboard.emit(&[key]).unwrap();
            }
        }
    }
}

/// What came of it.
#[derive(Debug)]
struct Came {
    /// Typed again for the others.
    typed: Vec<u16>,
    theirs: Vec<(u16, i32)>,
    grabs: usize,
}

impl Desk {
    /// Tries to take the keyboard while the script is typed. The clock of the
    /// others goes on: what they get is all that counts.
    fn play(self, script: Script) -> (Came, Player) {
        let Self {
            path,
            keyboard,
            mut input,
            between,
            mut others,
            _alone,
        } = self;
        drop(between);
        let past = Vec::new();
        *PLAY.lock().unwrap_or_else(PoisonError::into_inner) = Some(Play {
            script,
            past,
            keyboard,
        });
        let grab = input.take(&path);
        let play = PLAY.lock().unwrap_or_else(PoisonError::into_inner).take();
        let play = play.unwrap();
        let Grab::Missed(typed) = grab.unwrap() else {
            panic!("the keyboard was taken");
        };
        let mut theirs = Vec::new();
        others.settle();
        others.read_all(&mut theirs).unwrap();
        let theirs = keys(theirs.iter());
        let came = Came {
            typed,
            theirs: theirs
                .into_iter()
                .map(|(_, code, value)| (code, value))
                .collect(),
            grabs: play.past.iter().filter(|m| **m == Moment::Grabbed).count(),
        };
        let player = Player {
            path,
            keyboard: play.keyboard,
            input,
            others,
            _alone,
        };
        (came, player)
    }
}

struct Player {
    path: std::path::PathBuf,
    keyboard: VirtualDevice,
    input: Input,
    others: Node,
    _alone: MutexGuard<'static, ()>,
}

impl Player {
    fn theirs(&mut self) -> Vec<(u16, i32)> {
        let mut theirs = Vec::new();
        self.others.settle();
        self.others.read_all(&mut theirs).unwrap();
        let theirs = keys(theirs.iter());
        theirs
            .into_iter()
            .map(|(_, code, value)| (code, value))
            .collect()
    }

    fn key(&mut self, code: u16, value: i32) {
        let key = InputEvent::new(evdev::EventType::KEY, code, value);
        self.keyboard.emit(&[key]).unwrap();
    }
}

/// The release falls into the grab: the others get it afterwards, once, and no
/// second press.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh keyrx_os_linux"]
fn a_release_that_fell_into_the_grab_is_told_to_the_others() {
    use Moment::{BeforeGrab, BeforeReturn, Grabbed};
    let _limit = Limit::new();
    let cases: [(&str, Script, &[u16], usize); 3] = [
        (
            "in the grab",
            &[(BeforeGrab, 0, &[(K, 1)]), (Grabbed, 0, &[(K, 0)])],
            &[],
            1,
        ),
        (
            "after the last look",
            &[(BeforeGrab, 0, &[(K, 1)]), (BeforeReturn, 0, &[(K, 0)])],
            &[],
            2,
        ),
        (
            "with one more key, which nobody else saw",
            &[
                (BeforeGrab, 0, &[(K, 1)]),
                (Grabbed, 0, &[(L, 1), (K, 0), (L, 0)]),
            ],
            &[L],
            1,
        ),
    ];
    for (what, script, typed, grabs) in cases {
        let (came, mut player) = Desk::new().play(script);
        println!("{what}: {came:?}");
        assert_eq!(came.theirs, [(K, 1), (K, 0)], "{what}");
        assert_eq!(came.typed, typed, "{what}");
        assert_eq!(came.grabs, grabs, "{what}");
        assert_eq!(player.input.stuck, [0_u16; 0], "{what}");
        // And it is taken like any other.
        assert!(
            matches!(player.input.take(&player.path).unwrap(), Grab::Yes),
            "{what}"
        );
        assert_eq!(player.theirs(), [], "{what}");
    }
}

/// While the first key is put right, the same happens to a second one.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh keyrx_os_linux"]
fn a_second_key_is_put_right_as_well() {
    use Moment::{BeforeGrab, BeforeReturn};
    let _limit = Limit::new();
    let (came, player) = Desk::new().play(&[
        (BeforeGrab, 0, &[(K, 1)]),
        (BeforeReturn, 0, &[(K, 0)]),
        (BeforeGrab, 1, &[(L, 1)]),
        (BeforeReturn, 1, &[(L, 0)]),
    ]);
    assert_eq!(came.theirs, [(K, 1), (L, 1), (K, 0), (L, 0)]);
    assert_eq!((came.typed, came.grabs), (vec![], 3));
    assert_eq!(player.input.stuck, [0_u16; 0]);
}

/// Somebody presses the key again a moment before we would: it is theirs, and
/// its release comes from them.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh keyrx_os_linux"]
fn a_key_that_is_pressed_again_is_not_released() {
    use Moment::{BeforeGrab, BeforePress, Grabbed};
    let _limit = Limit::new();
    let (came, mut player) = Desk::new().play(&[
        (BeforeGrab, 0, &[(K, 1)]),
        (Grabbed, 0, &[(K, 0)]),
        (BeforePress, 0, &[(K, 1)]),
    ]);
    assert_eq!(came.theirs, [(K, 1)], "still held");
    assert_eq!(came.typed, [K], "the others know of one press");
    player.key(K, 0);
    assert_eq!(player.theirs(), [(K, 0)]);
}

/// A key that somebody holds is left alone.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh keyrx_os_linux"]
fn a_key_that_is_held_is_not_released() {
    let _limit = Limit::new();
    let (came, mut player) = Desk::new().play(&[(Moment::BeforeGrab, 0, &[(K, 1)])]);
    assert_eq!((came.theirs, came.grabs), (vec![(K, 1)], 1));
    player.key(K, 0);
    assert_eq!(player.theirs(), [(K, 0)]);
}

/// The key is tapped again while our own press of it is on: the kernel drops the
/// press, but its release shows that there was one.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh keyrx_os_linux"]
fn a_tap_that_our_own_press_swallowed_is_typed() {
    use Moment::{BeforeGrab, BeforeReturn, Free, Grabbed};
    let _limit = Limit::new();
    let cases: [(&str, Script); 2] = [
        (
            "while the keyboard is ours",
            &[
                (BeforeGrab, 0, &[(K, 1)]),
                (Grabbed, 0, &[(K, 0)]),
                (BeforeReturn, 0, &[(K, 1), (K, 0)]),
            ],
        ),
        (
            "when it is free already",
            &[
                (BeforeGrab, 0, &[(K, 1)]),
                (Grabbed, 0, &[(K, 0)]),
                (Free, 0, &[(K, 1), (K, 0)]),
            ],
        ),
    ];
    for (what, script) in cases {
        let (came, mut player) = Desk::new().play(script);
        println!("{what}: {came:?}");
        assert_eq!(came.theirs, [(K, 1), (K, 0)], "{what}");
        assert_eq!(came.typed, [K], "{what}");
        assert_eq!(player.input.stuck, [0_u16; 0], "{what}");
        assert!(
            matches!(player.input.take(&player.path).unwrap(), Grab::Yes),
            "{what}"
        );
        assert_eq!(player.theirs(), [], "{what}");
    }
}

/// The limit of all this, and it is the kernel's: a key that is pressed while our
/// own press of it is on, and still held when we release ours, leaves nothing
/// behind. Not the press and not the release that follows.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh keyrx_os_linux"]
fn a_press_that_is_still_held_when_ours_ends_is_gone_without_a_trace() {
    use Moment::{BeforeGrab, Free, Grabbed};
    let _limit = Limit::new();
    let (came, mut player) = Desk::new().play(&[
        (BeforeGrab, 0, &[(K, 1)]),
        (Grabbed, 0, &[(K, 0)]),
        (Free, 0, &[(K, 1)]),
    ]);
    assert_eq!(came.theirs, [(K, 1), (K, 0)]);
    assert_eq!(came.typed, [0_u16; 0]);
    player.key(K, 0);
    assert_eq!(player.theirs(), []);
    // Only that one tap: nothing stays down, and the next one arrives.
    assert_eq!(player.input.stuck, [0_u16; 0]);
    player.key(K, 1);
    player.key(K, 0);
    assert_eq!(player.theirs(), [(K, 1), (K, 0)]);
}

/// The other limit, and no order of calls removes it: a release that fell into
/// the grab can be told only after the keyboard is free. Who taps the key again
/// before that is seen by the others as pressing a key that is down. Nothing
/// stays down, and no press is missing.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh keyrx_os_linux"]
fn a_tap_before_the_release_could_be_told_joins_the_one_before() {
    use Moment::{BeforeGrab, BeforeReturn, Returned};
    let _limit = Limit::new();
    let (came, player) = Desk::new().play(&[
        (BeforeGrab, 0, &[(K, 1)]),
        // Held when we looked, so no press of ours could cover it.
        (BeforeReturn, 0, &[(K, 0)]),
        (Returned, 0, &[(K, 1), (K, 0)]),
    ]);
    assert_eq!(came.theirs, [(K, 1), (K, 1), (K, 0)]);
    assert_eq!(came.typed, [0_u16; 0]);
    assert_eq!(player.input.stuck, [0_u16; 0]);
}

/// A pause can come before the next try. The keys that are down for the others
/// are not forgotten with it, and neither is a key that is held just then.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh keyrx_os_linux"]
fn letting_go_puts_the_keys_right_first() {
    let _limit = Limit::new();
    let mut desk = Desk::new();
    let key = |code, value| InputEvent::new(evdev::EventType::KEY, code, value);
    desk.keyboard.emit(&[key(K, 1)]).unwrap();
    crate::handover::grab(desk.input.device.fd()).unwrap();
    desk.keyboard.emit(&[key(K, 0)]).unwrap();
    crate::handover::ungrab(desk.input.device.fd());
    // As `give_back` leaves it: all that the witness got is read.
    desk.input.witness.read_all(&mut Vec::new()).unwrap();
    desk.input.stuck = vec![K];
    desk.input.let_go(&mut Vec::new());
    let mut theirs = Vec::new();
    desk.others.settle();
    desk.others.read_all(&mut theirs).unwrap();
    let theirs: Vec<_> = keys(theirs.iter()).iter().map(|k| (k.1, k.2)).collect();
    assert_eq!(theirs, [(K, 1), (K, 0)]);
    assert_eq!(desk.input.stuck, [0_u16; 0]);
}

/// Without the right to write, the keyboard is taken all the same, and the key
/// is told until the others see it come up.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh keyrx_os_linux"]
fn without_the_right_to_write_the_key_is_told() {
    let _limit = Limit::new();
    let mut desk = Desk::new();
    let number = stat(&desk.path).unwrap().st_rdev;
    let copy = std::env::temp_dir().join(format!("only-read-{}", clock::now()));
    let number = makedev(nix::sys::stat::major(number), nix::sys::stat::minor(number));
    mknod(
        &copy,
        SFlag::S_IFCHR,
        Mode::from_bits_truncate(0o444),
        number,
    )
    .unwrap();
    // Root may write to everything.
    seteuid(Uid::from_raw(65534)).unwrap();
    let opened = Input::open(KeyboardId(0), &copy);
    seteuid(Uid::from_raw(0)).unwrap();
    desk.input = opened.unwrap();

    let script: Script = &[
        (Moment::BeforeGrab, 0, &[(K, 1)]),
        (Moment::Grabbed, 0, &[(K, 0)]),
    ];
    let (came, mut player) = desk.play(script);
    assert_eq!(came.theirs, [(K, 1)]);
    assert_eq!(player.input.stuck(), [K]);
    assert!(matches!(
        player.input.take(&player.path).unwrap(),
        Grab::Yes
    ));
    assert_eq!(player.input.stuck(), [K], "still");
    // The way out that is told, without closing the file.
    player.input.let_go(&mut Vec::new());
    player.key(K, 1);
    player.key(K, 0);
    assert!(matches!(
        player.input.take(&player.path).unwrap(),
        Grab::Yes
    ));
    assert_eq!(player.input.stuck(), [0_u16; 0]);
}
