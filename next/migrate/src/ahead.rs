//! Looks ahead on a copy of the new engine: would the old one go wrong?

use keyrx_engine::{Decision, DeviceId, Engine, Key, Keymap, Micros, Observer};

use crate::known::{Known, Watch, World};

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
    watches: Vec<Watch>,
    world: World,
    wrong: bool,
}

impl Ahead {
    pub fn new(new: &Engine, watches: &[Watch], world: &World) -> Self {
        Self {
            new: new.clone(),
            watches: watches.to_vec(),
            world: world.clone(),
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
        self.watches.iter_mut().for_each(Watch::next_call);
        for (_, device, decision) in log.0 {
            let (watches, world) = (&mut self.watches, &mut self.world);
            let known = watch(watches, self.new.keymap(), world, device, decision);
            self.wrong |= known.is_some();
        }
    }
}

/// The next moment that belongs to `device` alone, so that two keyboards are
/// never due together. Limits are whole milliseconds and keep the remainder:
/// `grid`, at least the number of keyboards, divides 1000.
pub fn on_grid(now: Micros, device: usize, grid: Micros) -> Micros {
    now.next_multiple_of(grid) + device as Micros
}

/// Follows one decision; whether the old engine goes wrong at it.
pub fn watch(
    watches: &mut [Watch],
    keymap: &Keymap,
    world: &mut World,
    device: DeviceId,
    decision: Decision,
) -> Option<Known> {
    if let Decision::Layer { layer, on } = decision {
        world.layer(layer, on);
    }
    let watch = watches.get_mut(usize::from(device.0))?;
    watch.see(keymap, world, decision)
}

pub fn device_id(index: usize) -> DeviceId {
    DeviceId(u16::try_from(index).unwrap_or(u16::MAX))
}
