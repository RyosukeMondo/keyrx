//! The rules in `changed.rs`, old and new engine side by side, and that the
//! comparison excuses a stream only where such a rule acts.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod common;

use std::sync::Arc;

use common::{both, config, on_layer};
use keyrx_core::config::{BaseKeyMapping as Old, ConfigRoot, KeyCode, KeyMapping};
use keyrx_engine::{Decision, DeviceId, Ended, Key, Ordinary};
use keyrx_migrate::changed::{Cause, Changed, Watching};
use keyrx_migrate::known::Watch;
use keyrx_migrate::{check::check, convert};

use KeyCode::{CapsLock, Escape, LCtrl, LShift, Tab, A, B, X};

/// Down and up of one key.
fn tap(key: KeyCode) -> [(KeyCode, bool); 2] {
    [(key, true), (key, false)]
}

/// The comparison finds nothing that is not explained, and still compares most
/// streams to their end.
fn agrees_elsewhere(config: &ConfigRoot) {
    let report = check(config, &Arc::new(convert(config).keymap), 1, 40_000);
    assert!(report.differences.is_empty(), "{report:?}");
    assert!(report.whole == report.streams, "{report:?}");
}

#[test]
fn shift_released_first_still_counts() {
    let config = config(vec![KeyMapping::Base(Old::TapHoldKey {
        from: Tab,
        tap: Some(Escape),
        hold: LCtrl,
        threshold_ms: 200,
    })]);
    let keys = [
        (0, LShift, true),
        (50, Tab, true),
        (80, LShift, false),
        (100, Tab, false),
    ];
    let (old, new, ..) = both(&config, &keys);
    let shift = tap(LShift);
    assert_eq!(old, [shift, tap(Escape)].concat());
    assert_eq!(new, [&shift[..1], &tap(Escape), &shift[1..]].concat());
    agrees_elsewhere(&config);

    // The same with a layer.
    let config = self::config(vec![
        KeyMapping::modifier(CapsLock, 0),
        KeyMapping::tap_hold(Tab, Escape, 1, 200),
        on_layer(0, Old::Simple { from: A, to: X }),
    ]);
    let keys = [
        (0, CapsLock, true),
        (50, Tab, true),
        (60, A, true),
        (80, CapsLock, false),
        (100, Tab, false),
        (110, A, false),
    ];
    let (old, new, ..) = both(&config, &keys);
    assert_eq!((old[2], new[2]), ((A, true), (X, true)));
    agrees_elsewhere(&config);
}

#[test]
fn a_one_shot_counts_for_a_key_pressed_in_time() {
    let config = config(vec![
        KeyMapping::tap_hold(Tab, Escape, 1, 200),
        KeyMapping::Base(Old::OneShot {
            from: A,
            modifier: LShift,
            timeout_ms: 100,
        }),
    ]);
    let keys = [
        (0, A, true),
        (10, A, false),
        (60, Tab, true),
        (150, Tab, false),
    ];
    let (old, new, ..) = both(&config, &keys);
    let shift = tap(LShift);
    assert_eq!(old, [shift, tap(Escape)].concat());
    assert_eq!(new, [&shift[..1], &tap(Escape), &shift[1..]].concat());
    agrees_elsewhere(&config);
}

#[test]
fn a_one_shot_key_held_or_pressed_again_is_an_ordinary_modifier() {
    let config = config(vec![KeyMapping::Base(Old::OneShot {
        from: A,
        modifier: LShift,
        timeout_ms: 0,
    })]);
    let x = (X, true);
    let shift = tap(LShift);
    let held = [(0, A, true), (300, A, false), (310, X, true)];
    let (old, new, ..) = both(&config, &held);
    assert_eq!(old, [shift[0], x, shift[1]]);
    assert_eq!(new, [shift[0], shift[1], x]);
    let twice = [
        (0, A, true),
        (10, A, false),
        (20, A, true),
        (30, X, true),
        (40, A, false),
    ];
    let (old, new, ..) = both(&config, &twice);
    assert_eq!(old, [shift[0], shift[1], x]);
    assert_eq!(new, [shift[0], x, shift[1]]);
    agrees_elsewhere(&config);
}

#[test]
fn a_tap_arrives_although_another_key_holds_its_output() {
    let config = config(vec![KeyMapping::Base(Old::Sequence {
        from: Tab,
        keys: vec![A],
    })]);
    let keys = [(0, A, true), (10, Tab, true), (20, Tab, false)];
    let (old, new, ..) = both(&config, &keys);
    let a = tap(A);
    assert_eq!(old, [a[0]]);
    assert_eq!(new, [a[0], a[1], a[0]]);
    agrees_elsewhere(&config);
}

/// What the watcher says to decisions of an engine with two keyboards.
fn causes(decisions: &[(u16, Decision)]) -> Vec<Option<Cause>> {
    let keymap = convert(&config(vec![KeyMapping::simple(A, B)])).keymap;
    let watch = || Watch::new(Vec::new(), Some(0));
    let mut watching = Watching::new(vec![watch(), watch()], 0);
    let see = |&(device, decision)| watching.see(&keymap, DeviceId(device), decision);
    decisions.iter().map(see).collect()
}

#[test]
fn only_an_earlier_key_is_a_release_that_waits() {
    let waits = |key: u16, press| Decision::Waits {
        key: Key(key),
        press,
        behind: Key(9),
        on: DeviceId(0),
        since: 0,
        nth: 0,
    };
    let earlier = Some(Cause::OnPurpose(Changed::ReleaseWaits));
    assert_eq!(
        causes(&[
            (0, waits(1, true)),
            (0, waits(1, false)),
            (0, waits(2, false))
        ]),
        [None, None, earlier]
    );
}

#[test]
fn only_another_keyboard_makes_a_one_shot_end_differently() {
    let press = |device, key| {
        let key = Key(key);
        let (press, nth) = (true, 0);
        (device, Decision::Input { key, press, nth })
    };
    let modifier = Key(0x100);
    let used = |device| {
        let ended = Ended::Used;
        let key = Key(8);
        (
            device,
            Decision::Unlatched {
                key,
                modifier,
                ended,
            },
        )
    };
    let elsewhere = Some(Cause::OnPurpose(Changed::OneShotOfAllKeyboards));
    assert_eq!(
        causes(&[press(0, 1), used(0), press(1, 1), used(0), used(1)]),
        [None, None, None, elsewhere, None]
    );
    let released = |why| (0, Decision::NotLatched { modifier, why });
    assert_eq!(
        causes(&[released(Ordinary::Used), released(Ordinary::UsedElsewhere)]),
        [None, elsewhere]
    );
}
