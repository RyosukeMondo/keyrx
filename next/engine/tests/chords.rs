//! Chords against a plain description of the rule: which presses belong
//! together, worked out from the list of events alone.
#![allow(clippy::indexing_slicing)]

use std::sync::Arc;

use keyrx_engine::*;
use proptest::prelude::*;

/// What chord number N sends.
const CHORD: u16 = 0x240;
const LETTERS: u16 = 5;

/// `(at, letter, down)`
type Event = (Micros, u16, bool);

fn chords() -> impl Strategy<Value = Vec<Vec<u16>>> {
    let all: Vec<u16> = (0..LETTERS).collect();
    prop::collection::vec(prop::sample::subsequence(all, 2..=4), 1..5).prop_map(|mut chords| {
        chords.sort_unstable();
        chords.dedup();
        chords
    })
}

fn typing() -> impl Strategy<Value = Vec<Event>> {
    prop::collection::vec((0u64..40, 0..LETTERS), 0..40).prop_map(|presses| {
        let (mut now, mut down, mut events) = (0, Vec::new(), Vec::new());
        for (wait, key) in presses {
            now += wait;
            let was = down.iter().position(|d| *d == key);
            match was {
                Some(at) => drop(down.remove(at)),
                None => down.push(key),
            }
            events.push((now, key, was.is_none()));
        }
        for key in down {
            now += 1;
            events.push((now, key, false));
        }
        events
    })
}

fn keymap(chords: &[Vec<u16>], within: Micros) -> Arc<Keymap> {
    let rules = (CHORD..).zip(chords).map(|(sends, keys)| Rule {
        key: Key(keys[0]),
        with: keys[1..].iter().map(|&k| Key(k)).collect(),
        when: Vec::new(),
        action: Action::Keys(vec![Key(sends)]),
        line: 0,
    });
    Arc::new(Keymap {
        blocks: vec![Block::new("*".into(), rules.collect()).with_chord_time(within)],
        layers: Vec::new(),
    })
}

/// What should go down, in order: letters and chords, with the letters used.
fn expected(chords: &[Vec<u16>], within: Micros, events: &[Event]) -> Vec<(u16, Vec<u16>)> {
    let mut presses: Vec<usize> = (0..events.len()).filter(|&i| events[i].2).collect();
    let mut out = Vec::new();
    while !presses.is_empty() {
        let first = presses[0];
        let (start, letter, _) = events[first];
        let mut group = vec![letter];
        // Grows until time, a release, a stranger, or the longest chord.
        for (index, &(at, key, press)) in events.iter().enumerate().skip(first + 1) {
            if press && !presses.contains(&index) {
                continue; // It belongs to an earlier chord.
            }
            let could = |g: &[u16]| {
                let fits = chords.iter().filter(|c| g.iter().all(|k| c.contains(k)));
                fits.map(Vec::len).max()
            };
            let ended = at >= start + within || (!press && group.contains(&key));
            if ended || could(&group).is_none_or(|most| most == group.len()) {
                break;
            }
            if press {
                group.push(key);
                if could(&group).is_none() {
                    group.pop();
                    break;
                }
            }
        }
        let complete = |c: &&Vec<u16>| c.contains(&letter) && c.iter().all(|k| group.contains(k));
        let last = |c: &Vec<u16>| group.iter().rposition(|k| c.contains(k));
        let best = chords.iter().filter(complete);
        let best = best.max_by_key(|c| (c.len(), std::cmp::Reverse(last(c))));
        let (sends, used) = match best {
            Some(chord) => {
                let number = chords.iter().position(|c| c == chord).unwrap_or(0);
                (CHORD + u16::try_from(number).unwrap_or(0), chord.clone())
            }
            None => (letter, vec![letter]),
        };
        for key in &used {
            let at = presses.iter().position(|&i| events[i].1 == *key);
            at.map(|at| presses.remove(at));
        }
        out.push((sends, used));
    }
    out
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(8000))]

    /// Every press is typed once, by itself or in one chord, in the order
    /// pressed, no later than the time for chords; the longest chord wins.
    #[test]
    fn every_press_is_typed_once(chords in chords(), within in 1u64..100, events in typing()) {
        let mut engine = Engine::new(keymap(&chords, within));
        let keyboard = engine.attach(vec!["k".into()]);
        let (mut out, mut sent) = (Vec::new(), Vec::new());
        let mut note = |at: Micros, _: DeviceId, decision: Decision| {
            if let Decision::Sent { key, press } = decision {
                sent.push((at, key.0, press));
            }
        };
        for &(at, key, press) in &events {
            engine.key(at, keyboard, Key(key), press, &mut out, &mut note);
        }
        engine.advance(1_000_000, &mut out, &mut note);
        prop_assert!(engine.at_rest());
        let expected = expected(&chords, within, &events);
        let down: Vec<u16> = sent.iter().filter(|s| s.2).map(|s| s.1).collect();
        prop_assert_eq!(&down, &expected.iter().map(|e| e.0).collect::<Vec<_>>());

        // Each goes down within the time, and up with the first of its keys.
        let mut left: Vec<Event> = events.clone();
        for (key, used) in expected {
            let mut pressed = Vec::new();
            let mut released = Vec::new();
            for letter in used {
                for (press, times) in [(true, &mut pressed), (false, &mut released)] {
                    let at = left.iter().position(|e| (e.1, e.2) == (letter, press));
                    times.extend(at.map(|at| left.remove(at).0));
                }
            }
            let mut take = |press| {
                let at = sent.iter().position(|s| (s.1, s.2) == (key, press));
                at.map(|at| sent.remove(at).0)
            };
            let (first, up) = (pressed.iter().min().copied(), released.iter().min().copied());
            let (Some(first), Some(up)) = (first, up) else {
                return Err(TestCaseError::fail("no press"));
            };
            let went_down = take(true);
            prop_assert!(went_down.is_some_and(|at| at >= first && at <= first + within));
            // A release that came during the wait for another key is not lost.
            prop_assert!(take(false).is_some_and(|at| at >= up && at <= up + within));
        }
    }
}

/// The release of a key can wait while the key goes down again and completes a
/// chord. It belongs to the press before, seen or not, and the chord stays.
#[test]
fn a_release_never_ends_a_later_press() {
    let shift = 0x100;
    for seen in [false, true] {
        let mut engine = Engine::new(keymap(&[vec![1, shift]], 50));
        let keyboard = engine.attach(vec!["k".into()]);
        let (mut out, mut repeats) = (Vec::new(), 0);
        let mut note = |_: Micros, _: DeviceId, decision: Decision| {
            repeats += usize::from(matches!(decision, Decision::Repeat { .. }));
        };
        let events = [
            (0, shift, true),
            (100, 1, true),
            (105, shift, false),
            (110, shift, true),
            (400, shift, true),
        ];
        for &(at, key, press) in &events[usize::from(!seen)..] {
            engine.key(at, keyboard, Key(key), press, &mut out, &mut note);
        }
        let emit = |key, press| Emit {
            key: Key(key),
            press,
        };
        let mut expected = vec![emit(CHORD, true), emit(shift, false)];
        if seen {
            expected.insert(0, emit(shift, true));
        }
        assert_eq!(out, expected);
        engine.key(500, keyboard, Key(shift), false, &mut out, &mut note);
        assert_eq!(out.pop(), Some(emit(CHORD, false)));
        engine.key(510, keyboard, Key(1), false, &mut out, &mut note);
        assert_eq!((out, repeats), (expected, 1));
        assert!(engine.at_rest());
    }
}
