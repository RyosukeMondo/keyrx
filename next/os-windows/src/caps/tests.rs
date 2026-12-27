#![allow(clippy::unwrap_used)]
use std::cell::Cell;

use super::*;
use crate::front::Front;

const CTRL: u32 = 0x1D;
/// How the Japanese layout writes `CapsLock`: with its release, and without.
const ORDINARY: u32 = 0x14;
const ALPHANUMERIC: u32 = 0xF0;

fn key(scan: u32, vk: u32, down: bool) -> Raw {
    Raw {
        scan,
        vk,
        down,
        ..Raw::default()
    }
}

fn ctrl(down: bool) -> Raw {
    key(CTRL, 0xA2, down)
}

/// `CapsLock` is stopped, down, and its release promised.
fn promised(japanese: Option<bool>) -> Front {
    let front = Front::default();
    front.layout_is(Some(false), 0);
    front.layout_is(japanese, 0);
    {
        let mut inner = front.lock();
        let all = inner.roster.rest();
        inner.gate.take(all, [], (0, 0));
    }
    // It asks and the layout answers.
    let answer = || front.caps.saw(&key(0x3A, ORDINARY, true));
    front.see(&key(0x3A, ORDINARY, true), || 0, answer);
    assert!(front.caps.is_promised() && front.lock().gate.holds(CAPS_LOCK));
    front
}

fn asks(front: &Front, raw: &Raw) -> bool {
    let asked = Cell::new(false);
    front.see(raw, || 0, || asked.set(true));
    asked.get()
}

#[test]
fn only_a_layout_that_is_surely_another_one_is_not_asked_beside_ctrl() {
    for (japanese, is_asked) in [(Some(false), false), (Some(true), true), (None, true)] {
        let front = promised(japanese);
        assert_eq!(asks(&front, &ctrl(true)), is_asked, "{japanese:?}");
    }
}

/// The window in front says nothing, but the key itself does.
#[test]
fn a_caps_lock_without_a_release_shows_the_layout() {
    let front = promised(Some(false));
    front.caps.saw(&key(0x3A, ALPHANUMERIC, true));
    front.caps.saw(&key(0x3A, ORDINARY, true));
    assert!(asks(&front, &ctrl(true)));
}

/// What asks would reach the programs, and nothing is promised any more.
#[test]
fn a_ctrl_that_comes_late_asks_nothing_and_breaks_the_promise() {
    let front = promised(Some(true));
    let late = Raw {
        late: true,
        ..ctrl(true)
    };
    assert!(!asks(&front, &late));
    assert!(!front.caps.is_promised());
}

/// The hook heard of the press only. Raw Input tells that Ctrl is up again.
#[test]
fn a_ctrl_that_is_told_to_be_up_hides_nothing() {
    let front = promised(Some(true));
    front.see(&ctrl(true), || 0, || ());
    front.caps.saw(&key(0x3A, ORDINARY, true));
    assert!(front.caps.is_beside_one());
    front.went_by(
        &Raw {
            time: 5,
            ..ctrl(false)
        },
        || 1,
    );
    assert!(!asks(&front, &key(0x3A, ORDINARY, true)));
}
