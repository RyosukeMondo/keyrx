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

/// A copy of a stream's new engine that runs ahead of it.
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

    /// Types `typed` at `now` while `down` is down, waits for everything that
    /// is still due, then lets go of every key.
    pub fn goes_wrong(
        mut self,
        now: Micros,
        typed: Option<Typed>,
        mut down: Vec<(usize, Key)>,
        grid: Micros,
    ) -> bool {
        self.advance(now);
        if let Some((device, key, press)) = typed {
            self.key(now, device, key, press);
            if press {
                down.push((device, key));
            } else {
                down.retain(|d| *d != (device, key));
            }
        }
        let mut later = now + 100_000_000;
        self.advance(later);
        for (device, key) in down.into_iter().rev() {
            later = on_grid(later + 1_000, device, grid);
            self.advance(later);
            self.key(later, device, key, false);
        }
        self.wrong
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
