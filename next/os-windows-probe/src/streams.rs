//! Makes up typing on two keyboards, the same for the same seed.

use crate::stroke::{Device, Stroke};
use crate::Micros;

/// SplitMix64: small, and good enough for typing.
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// From 0 up to 1.
    pub fn share(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Waiting time with the given middle, often short and sometimes long.
    pub fn wait(&mut self, mean: f64) -> Micros {
        (-mean * (1.0 - self.share()).ln()) as Micros
    }

    fn below(&mut self, end: u16) -> u16 {
        (self.share() * f64::from(end)) as u16
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Typing {
    /// One person who changes the keyboard after this many keys on average.
    Turns(f64),
    /// Both keyboards typed on at once, with this many different keys.
    Together(u16),
}

pub struct Event {
    pub at: Micros,
    pub stroke: Stroke,
    pub device: Device,
}

const BETWEEN_KEYS: f64 = 130_000.0;
const HELD_AT_LEAST: Micros = 40_000;
const HELD_MORE: f64 = 50_000.0;

/// `keys` presses and their releases, in the order of time.
pub fn typing(dice: &mut Dice, how: Typing, keys: usize) -> Vec<Event> {
    let mut events = match how {
        Typing::Turns(keys_in_turn) => {
            let mut device = 1;
            let turn = |dice: &mut Dice| {
                if dice.share() < 1.0 / keys_in_turn {
                    device = 3 - device;
                }
                Device(device)
            };
            hand(dice, keys, 40, turn)
        }
        Typing::Together(different) => {
            let mut both = hand(dice, keys / 2, different, |_| Device(1));
            both.extend(hand(dice, keys / 2, different, |_| Device(2)));
            both
        }
    };
    events.sort_by_key(|e| e.at);
    events
}

fn hand(
    dice: &mut Dice,
    keys: usize,
    different: u16,
    mut device: impl FnMut(&mut Dice) -> Device,
) -> Vec<Event> {
    let mut events = Vec::with_capacity(keys * 2);
    // When each key is up again: a finger cannot press a key that is down.
    let mut up = vec![0; usize::from(different)];
    let mut now = 0;
    for _ in 0..keys {
        now += 10_000 + dice.wait(BETWEEN_KEYS);
        let key = dice.below(different);
        let device = device(dice);
        let Some(free) = up.get_mut(usize::from(key)) else {
            continue;
        };
        let press = now.max(*free);
        let release = press + HELD_AT_LEAST + dice.wait(HELD_MORE);
        *free = release + 5_000;
        for (at, down) in [(press, true), (release, false)] {
            // Not 1, 0x1d or 0x11d: no key here has a meaning.
            let stroke = Stroke::of(0x200 + key, down);
            events.push(Event { at, stroke, device });
        }
    }
    events
}
