//! Simulated, not Windows: how often a program without a driver would take a
//! key for the wrong keyboard, if Raw Input came so late, so rarely or so
//! disordered. The real values come from a run of the probe.

use std::fmt::Write as _;

use crate::correlator::Correlator;
use crate::streams::{typing, Dice, Typing};
use crate::Micros;

/// When Raw Input tells about a stroke.
#[derive(Clone, Copy, Debug)]
pub enum Tells {
    /// At its own time, even while the hook waits.
    Alongside,
    /// Only after the hook let the key pass, and never if it stopped the key.
    AfterPass,
}

#[derive(Clone, Copy, Debug)]
pub struct World {
    pub typing: Typing,
    pub tells: Tells,
    /// Mean time from the key to its Raw Input message.
    pub delay: Micros,
    /// Share of messages that never come.
    pub loss: f64,
    /// The hook gives up after this and guesses.
    pub limit: Micros,
    /// Share of keys the hook stops, because a rule changes them.
    pub stopped: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Rates {
    pub presses: usize,
    /// Presses given to the other keyboard or to none.
    pub wrong: usize,
    /// Presses for which no message was there in time.
    pub guessed: usize,
    /// Sum of the time the hook held keys back.
    pub waited: Micros,
}

impl Rates {
    fn percent(self, part: usize) -> f64 {
        100.0 * part as f64 / self.presses.max(1) as f64
    }
}

/// Runs the correlator against made-up typing.
#[must_use]
pub fn simulate(world: World, keys: usize, seed: u64) -> Rates {
    let mut dice = Dice::new(seed);
    let events = typing(&mut dice, world.typing, keys);
    let mut rates = Rates::default();
    let mut correlator = Correlator::default();
    // Messages on their way: when they arrive and what they say.
    let mut coming = Vec::new();
    let mut free = 0;
    // Which keys were stopped at their press; their release is stopped too.
    let mut stopped = Vec::new();
    // Alongside, a message does not wait for the hook, so all are sent first.
    if matches!(world.tells, Tells::Alongside) {
        for event in &events {
            if dice.share() >= world.loss {
                let at = event.at + dice.wait(world.delay as f64);
                coming.push((at, event.stroke, event.device));
            }
        }
        coming.sort_by_key(|(at, ..)| *at);
        coming.reverse();
    }
    for event in &events {
        // Windows calls the hook for one key after the other.
        let start = event.at.max(free);
        let end = start + world.limit;
        let mut now = start;
        let known = loop {
            deliver(&mut coming, now, &mut correlator);
            if let Some(device) = correlator.device(now, event.stroke) {
                break Some(device);
            }
            match coming.last() {
                Some((at, ..)) if *at <= end => now = *at,
                _ => break None,
            }
        };
        if known.is_none() {
            now = end;
        }
        free = now;
        let device = known.or_else(|| correlator.guess(now, event.stroke));
        if event.stroke.down {
            rates.presses += 1;
            rates.guessed += usize::from(known.is_none());
            rates.wrong += usize::from(device != Some(event.device));
            rates.waited += now - event.at;
        }
        if matches!(world.tells, Tells::AfterPass) {
            let key = (event.stroke.released(), event.device);
            let stop = if event.stroke.down {
                dice.share() < world.stopped
            } else {
                stopped.contains(&key)
            };
            stopped.retain(|k| *k != key);
            if stop && event.stroke.down {
                stopped.push(key);
            }
            if !stop && dice.share() >= world.loss {
                let at = now + 1 + dice.wait(world.delay as f64);
                let after = coming.partition_point(|(a, ..)| *a > at);
                coming.insert(after, (at, event.stroke, event.device));
            }
        }
    }
    rates
}

type Message = (Micros, crate::stroke::Stroke, crate::stroke::Device);

/// `coming` has the next message at its end.
fn deliver(coming: &mut Vec<Message>, now: Micros, correlator: &mut Correlator) {
    while coming.last().is_some_and(|(at, ..)| *at <= now) {
        if let Some((at, stroke, device)) = coming.pop() {
            correlator.raw(at, stroke, device);
        }
    }
}

const TYPINGS: [(&str, Typing); 4] = [
    ("one person, changes every 200 keys", Typing::Turns(200.0)),
    ("one person, changes every 5 keys", Typing::Turns(5.0)),
    ("both at once, 40 different keys", Typing::Together(40)),
    ("both at once, 4 different keys", Typing::Together(4)),
];

/// All tables, as text.
#[must_use]
pub fn tables(keys: usize, seed: u64) -> String {
    let mut text = format!("SIMULATED, NOT WINDOWS. {keys} presses per row, seed {seed}.\n");
    for (name, typing) in TYPINGS {
        let _ = writeln!(text, "\n{name}\n  Raw Input alongside the hook");
        let _ = writeln!(
            text,
            "  delay   lost   wait up to   not in time   wrong    held back"
        );
        for delay in [200, 1_000, 4_000] {
            for loss in [0.0, 0.01] {
                for limit in [500, 2_000, 10_000] {
                    let world = World {
                        typing,
                        tells: Tells::Alongside,
                        delay,
                        loss,
                        limit,
                        stopped: 1.0,
                    };
                    let r = simulate(world, keys, seed);
                    let _ = writeln!(
                        text,
                        "  {:>4} ms {:>4} %  {:>7} ms   {:>9.3} %  {:>7.3} %  {:>7.2} ms",
                        delay as f64 / 1000.0,
                        loss * 100.0,
                        limit as f64 / 1000.0,
                        r.percent(r.guessed),
                        r.percent(r.wrong),
                        r.waited as f64 / 1000.0 / r.presses.max(1) as f64,
                    );
                }
            }
        }
        let _ = writeln!(
            text,
            "  Raw Input only after the key passed: always a guess"
        );
        for stopped in [0.0, 0.1, 0.5, 1.0] {
            let world = World {
                typing,
                tells: Tells::AfterPass,
                delay: 1_000,
                loss: 0.0,
                limit: 0,
                stopped,
            };
            let r = simulate(world, keys, seed);
            let _ = writeln!(
                text,
                "  {:>4} % of the keys changed by rules: wrong or unknown {:>7.3} %",
                stopped * 100.0,
                r.percent(r.wrong)
            );
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEYS: usize = 20_000;

    fn world(typing: Typing) -> World {
        World {
            typing,
            tells: Tells::Alongside,
            delay: 0,
            loss: 0.0,
            limit: 2_000,
            stopped: 1.0,
        }
    }

    #[test]
    fn with_every_message_at_once_nothing_is_wrong() {
        for (name, typing) in TYPINGS {
            let r = simulate(world(typing), KEYS, 1);
            assert_eq!((r.wrong, r.guessed, r.waited), (0, 0, 0), "{name}");
            assert_eq!(r.presses, KEYS);
        }
    }

    #[test]
    fn a_message_that_cannot_come_in_time_leaves_only_guesses() {
        let world = World {
            tells: Tells::AfterPass,
            stopped: 0.0,
            ..world(Typing::Turns(5.0))
        };
        let r = simulate(world, KEYS, 1);
        assert_eq!(r.guessed, r.presses);
        // Wrong about once per change of the keyboard.
        assert!((0.18..0.24).contains(&(r.wrong as f64 / r.presses as f64)));
    }

    #[test]
    fn if_every_key_is_stopped_the_guess_never_learns() {
        let world = World {
            tells: Tells::AfterPass,
            ..world(Typing::Turns(5.0))
        };
        let r = simulate(world, KEYS, 1);
        assert_eq!(r.wrong, r.presses);
    }

    #[test]
    fn more_loss_and_less_waiting_make_more_mistakes() {
        let wrong = |loss, delay, limit| {
            let world = World {
                loss,
                delay,
                limit,
                ..world(Typing::Together(4))
            };
            simulate(world, KEYS, 1).wrong
        };
        assert!(wrong(0.0, 200, 10_000) < wrong(0.05, 200, 10_000));
        assert!(wrong(0.0, 4_000, 10_000) < wrong(0.0, 4_000, 500));
    }
}
