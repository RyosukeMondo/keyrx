//! Looks ahead on a copy of the new engine: would the engines differ, because
//! the old one goes wrong or a rule changed?

use keyrx_engine::{Decision, DeviceId, Engine, Key, Micros, Observer};

use crate::changed::Watching;

/// Keyboard, key, and whether it goes down.
pub type Typed = (usize, Key, bool);

#[derive(Default)]
pub struct Log(pub Vec<(Micros, DeviceId, Decision)>);

impl Observer for Log {
    const ON: bool = true;
    fn note(&mut self, at: Micros, device: DeviceId, decision: Decision) {
        self.0.push((at, device, decision));
    }
}

/// Longer than anything that ends by itself.
pub const LONG: Micros = 100_000_000;

/// Between two releases on a [`WayOut`].
pub const BETWEEN: Micros = 1_000;

/// A way to end a stream: every key goes up, the last one pressed first.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WayOut {
    AtOnce,
    /// After everything that is due has happened.
    AfterWaiting,
}

/// A copy of a stream's new engine that runs ahead of it.
#[derive(Clone)]
pub struct Ahead {
    new: Engine,
    watching: Watching,
    wrong: bool,
}

impl Ahead {
    pub fn new(new: &Engine, watching: &Watching) -> Self {
        Self {
            new: new.clone(),
            watching: watching.clone(),
            wrong: false,
        }
    }

    /// Types `typed` at `now` while `down` is down; how to let go of every key
    /// after that without a difference, if there is a way.
    pub fn way_out(
        mut self,
        now: Micros,
        typed: Option<Typed>,
        mut down: Vec<(usize, Key)>,
        grid: Micros,
    ) -> Option<WayOut> {
        self.advance(now);
        if let Some((device, key, press)) = typed {
            self.key(now, device, key, press);
            if press {
                down.push((device, key));
            } else {
                down.retain(|d| *d != (device, key));
            }
        }
        if self.wrong {
            return None;
        }
        let ways = [WayOut::AtOnce, WayOut::AfterWaiting];
        ways.into_iter().find(|way| {
            let mut ahead = self.clone();
            let mut at = now;
            if *way == WayOut::AfterWaiting {
                at += LONG;
                ahead.advance(at);
            }
            for &(device, key) in down.iter().rev() {
                at = on_grid(at + BETWEEN, device, grid);
                ahead.advance(at);
                ahead.key(at, device, key, false);
            }
            ahead.advance(at + LONG);
            !ahead.wrong
        })
    }

    fn key(&mut self, at: Micros, device: usize, key: Key, press: bool) {
        self.call(|new, log| {
            new.key(at, device_id(device), key, press, &mut Vec::new(), log);
        });
    }

    fn advance(&mut self, until: Micros) {
        while let Some(due) = self.new.next_deadline().filter(|&due| due <= until) {
            self.call(|new, log| new.advance(due, &mut Vec::new(), log));
        }
    }

    fn call(&mut self, run: impl FnOnce(&mut Engine, &mut Log)) {
        let mut log = Log::default();
        run(&mut self.new, &mut log);
        self.watching.next_call();
        for (_, device, decision) in log.0 {
            let cause = self.watching.see(self.new.keymap(), device, decision);
            self.wrong |= cause.is_some();
        }
    }
}

/// The next moment that belongs to `device` alone, so that two keyboards are
/// never due together. Limits are whole milliseconds and keep the remainder:
/// `grid`, at least the number of keyboards, divides 1000.
pub fn on_grid(now: Micros, device: usize, grid: Micros) -> Micros {
    now.next_multiple_of(grid) + device as Micros
}

pub fn device_id(index: usize) -> DeviceId {
    DeviceId(u16::try_from(index).unwrap_or(u16::MAX))
}
