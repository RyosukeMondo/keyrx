//! What a keyboard says twice, and what comes up during a pause.

use super::*;

const CTRL: u16 = 29;
const SHIFT: u16 = 42;
const ALT: u16 = 56;

/// A keyboard can say "up" again for a key that it said up before. That ends
/// our press, and looks like the rest of a tap that the kernel dropped.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh keyrx_os_linux"]
fn a_modifier_that_is_said_up_twice_is_not_typed() {
    use Moment::{BeforeGrab, BeforeReturn, Grabbed};
    let _limit = Limit::new();
    let (came, player) = Desk::new().play(&[
        (BeforeGrab, 0, &[(CTRL, 1), (SHIFT, 1), (ALT, 1)]),
        (Grabbed, 0, &[(CTRL, 0), (SHIFT, 0), (ALT, 0)]),
        (BeforeReturn, 0, &[(CTRL, 0), (SHIFT, 0), (ALT, 0)]),
    ]);
    assert_eq!(came.typed, [0_u16; 0], "{came:?}");
    let mut theirs = came.theirs.clone();
    theirs.sort_by_key(|(code, value)| (*code, 1 - *value));
    let once = [CTRL, SHIFT, ALT].map(|code| [(code, 1), (code, 0)]);
    assert_eq!(theirs, once.concat(), "{came:?}");
    assert_eq!(player.input.stuck, [0_u16; 0]);
}

/// A pause ends by putting the keys right. A key that was held all the time,
/// and comes up just then, has to come up for the others as well.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh keyrx_os_linux"]
fn a_held_key_that_comes_up_while_the_keys_are_put_right_is_not_forgotten() {
    let _limit = Limit::new();
    let mut desk = Desk::new();
    let key = |code, value| InputEvent::new(evdev::EventType::KEY, code, value);
    desk.keyboard.emit(&[key(K, 1)]).unwrap();
    crate::handover::grab(desk.input.device.fd()).unwrap();
    desk.keyboard.emit(&[key(K, 0)]).unwrap();
    crate::handover::ungrab(desk.input.device.fd());
    desk.keyboard.emit(&[key(L, 1)]).unwrap();
    desk.input.witness.settle();
    desk.input.witness.read_all(&mut Vec::new()).unwrap();
    desk.input.stuck = vec![K];
    *PLAY.lock().unwrap_or_else(PoisonError::into_inner) = Some(Play {
        script: &[(Moment::Grabbed, 0, &[(L, 0)])],
        past: Vec::new(),
        keyboard: desk.keyboard,
    });
    desk.input.let_go(&mut Vec::new());
    let play = PLAY.lock().unwrap_or_else(PoisonError::into_inner).take();
    let mut theirs = Vec::new();
    desk.others.settle();
    desk.others.read_all(&mut theirs).unwrap();
    let theirs: Vec<_> = keys(theirs.iter()).iter().map(|k| (k.1, k.2)).collect();
    drop(play);
    for code in [K, L] {
        assert!(theirs.contains(&(code, 0)), "{theirs:?}");
    }
    assert_eq!(desk.input.stuck, [0_u16; 0]);
}
