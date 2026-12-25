//! A pretend Windows in memory, for tests: a keyboard, a hook, a desktop.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use keyrx_engine::Micros;
use keyrx_host::os::{OsError, Waker};

use crate::drivers::{Plugged, Theirs};
use crate::front::{Front, QUESTION};
use crate::gate::Verdict;
use crate::keys::{Place, Raw};
use crate::machine::{Machine, Press};

#[derive(Debug, Default)]
struct World {
    now: Micros,
    hooked: bool,
    /// Another desktop is there, so nothing can be sent.
    locked: bool,
    /// A window of an administrator is in front.
    elevated: bool,
    /// The same, as far as keyrx was told.
    told: bool,
    typed: Vec<(Place, bool)>,
    down: Vec<Place>,
    another: bool,
    used: u32,
    /// Windows removed the hook and told nobody.
    hook_is_gone: bool,
}

/// Clones are the same computer. Its layout has `AltGr`.
#[derive(Clone, Debug, Default)]
pub struct Pc {
    world: Arc<Mutex<World>>,
    pub front: Arc<Front>,
}

impl World {
    fn arrive(&mut self, place: Place, down: bool) {
        self.typed.push((place, down));
        self.down.retain(|p| *p != place);
        if down {
            self.down.push(place);
        }
    }
}

const LEFT_CTRL: Place = Place(0x1D);
const ALT_GR: Place = Place(0xE038);

impl Pc {
    fn world(&self) -> MutexGuard<'_, World> {
        self.world.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn pass(&self, time: Micros) {
        self.world().now += time;
    }

    /// The hook sees it, if there is one, and then perhaps the desktop.
    fn event(&self, raw: &Raw, arrives: Place) {
        let (hooked, now) = {
            let world = self.world();
            let there = world.hooked && !world.hook_is_gone;
            let sees = there && !world.locked && !world.elevated;
            (sees, world.now)
        };
        if !hooked || self.front.see(raw, || now) == Verdict::Pass {
            self.world().arrive(arrives, raw.down);
        }
    }

    /// Before `AltGr` moves, Windows says that the left Ctrl did.
    fn made_up(&self, extra: usize, place: Place, down: bool) {
        if place == ALT_GR {
            let scan = 0x21D;
            let ctrl = Raw {
                scan,
                vk: 0xA2,
                down,
                extra,
                ..Raw::default()
            };
            self.event(&ctrl, LEFT_CTRL);
        }
    }

    /// Somebody presses, holds or releases a key.
    pub fn key(&self, place: Place, down: bool) {
        self.key_from(0, place, down);
    }

    /// The same on a keyboard that a driver marks: `extra` is what it writes.
    pub fn key_from(&self, extra: usize, place: Place, down: bool) {
        self.world().used += 1;
        self.made_up(extra, place, down);
        let send = place.send();
        let raw = Raw {
            scan: send.scan.into(),
            vk: send.vk.into(),
            extended: send.extended,
            down,
            extra,
            ..Raw::default()
        };
        self.event(&raw, place);
    }

    /// The screen is locked, or not any more. Windows keeps what is down.
    pub fn lock(&self, on: bool) {
        self.world().locked = on;
        self.front.out_of_sight(false);
    }

    /// A window of an administrator comes to the front, or goes.
    pub fn elevated(&self, on: bool) {
        self.elevated_silently(on);
        self.world().told = on;
        self.front.out_of_sight(on);
    }

    /// The same, but Windows does not report it.
    pub fn elevated_silently(&self, on: bool) {
        self.world().elevated = on;
    }

    pub fn lose_the_hook(&self) {
        self.world().hook_is_gone = true;
    }

    pub fn another_keyrx(&self) {
        self.world().another = true;
    }

    #[must_use]
    pub fn is_hooked(&self) -> bool {
        self.world().hooked
    }

    /// What the programs got since the last call.
    #[must_use]
    pub fn typed(&self) -> Vec<(Place, bool)> {
        std::mem::take(&mut self.world().typed)
    }

    /// What Windows believes to be down.
    #[must_use]
    pub fn held(&self) -> Vec<Place> {
        self.world().down.clone()
    }
}

impl Machine for Pc {
    fn now(&self) -> Micros {
        self.world().now
    }

    fn waker(&self) -> Waker {
        Arc::new(|| {})
    }

    /// Time moves only by [`Pc::pass`].
    fn sleep(&mut self, _: Option<Micros>) {}

    fn hook(&mut self, on: bool) -> Result<(), OsError> {
        let mut world = self.world();
        (world.hooked, world.hook_is_gone) = (on, false);
        Ok(())
    }

    fn look_around(&mut self) -> bool {
        let mut world = self.world();
        let on = world.elevated;
        if std::mem::replace(&mut world.told, on) != on {
            drop(world);
            self.front.out_of_sight(on);
        }
        on
    }

    fn send(&mut self, presses: &[Press]) -> usize {
        if self.world().locked {
            return 0;
        }
        if self.world().elevated {
            return presses.len();
        }
        let front = Arc::clone(&self.front);
        front.while_sending(presses, || {
            for press in presses {
                self.made_up(crate::front::OURS, press.place, press.down);
                self.world().arrive(press.place, press.down);
            }
        });
        presses.len()
    }

    fn used(&self) -> u32 {
        self.world().used
    }

    fn ask_hook(&mut self) -> bool {
        let (gone, locked) = {
            let world = self.world();
            (world.hook_is_gone || !world.hooked, world.locked)
        };
        if !gone && !locked {
            let question = Raw {
                injected: true,
                extra: QUESTION,
                ..Raw::default()
            };
            assert_eq!(self.front.see(&question, || 0), Verdict::Stop);
        }
        !locked
    }

    fn down(&self) -> Vec<Place> {
        self.held()
    }

    fn claim(&mut self) -> Result<bool, OsError> {
        Ok(!self.world().another)
    }
}

/// Pretend drivers and keyboards. Clones say the same.
#[derive(Clone, Debug, Default)]
pub struct Drivers {
    pub theirs: Theirs,
    pub ours: Vec<(u32, String)>,
    pub plugged: Vec<Plugged>,
}

impl crate::drivers::Drivers for Drivers {
    fn theirs(&self) -> Theirs {
        self.theirs.clone()
    }

    fn ours(&self) -> Vec<(u32, String)> {
        self.ours.clone()
    }

    fn plugged(&self) -> Vec<Plugged> {
        self.plugged.clone()
    }
}
