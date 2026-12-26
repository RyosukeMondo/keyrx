//! A pretend operating system in memory, for tests of the host.
//!
//! It behaves like a computer with a desktop: a keyboard that is not taken
//! types straight into the desktop, a taken one only into the host. What the
//! desktop got, and which keys it believes to be down, can be asked.

use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use keyrx_engine::{Key, Micros};

use crate::os::{Event, Keyboard, KeyboardId, Os, OsError, Signal, State, Taken, Waker};
use crate::protocol::Reason;

#[derive(Debug)]
struct Plugged {
    keyboard: Keyboard,
    down: Vec<Key>,
    taken: bool,
    /// The host waits for its keys to go up.
    awaited: bool,
}

#[derive(Debug, Default)]
struct World {
    now: Micros,
    next_id: u32,
    plugged: Vec<Plugged>,
    events: Vec<Event>,
    desktop: Vec<(Micros, Signal)>,
    woken: bool,
    /// Taking a keyboard fails with this.
    refuse: Option<String>,
    /// Another keyrx uses every keyboard.
    another: bool,
}

/// The computer. Clones are the same computer.
#[derive(Clone, Debug, Default)]
pub struct Computer {
    world: Arc<(Mutex<World>, Condvar)>,
    /// Time passes by itself; otherwise only [`Computer::pass`] moves it.
    since: Option<Instant>,
}

impl Computer {
    /// Time stands still until [`Computer::pass`]; waiting returns at once.
    #[must_use]
    pub fn stepped() -> Self {
        let computer = Self::default();
        computer.world().now = 1_000_000;
        computer
    }

    /// Time passes as it does.
    #[must_use]
    pub fn live() -> Self {
        Self {
            since: Some(Instant::now()),
            ..Self::default()
        }
    }

    fn world(&self) -> MutexGuard<'_, World> {
        let mut world = self.world.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(since) = self.since {
            world.now = Micros::try_from(since.elapsed().as_micros()).unwrap_or(Micros::MAX);
        }
        world
    }

    fn changed(&self) {
        self.world.1.notify_all();
    }

    #[must_use]
    pub fn now(&self) -> Micros {
        self.world().now
    }

    pub fn pass(&self, time: Micros) {
        self.world().now += time;
    }

    /// Plugs in a keyboard known by `names`.
    pub fn plug(&self, names: &[&str]) -> KeyboardId {
        let mut world = self.world();
        let id = KeyboardId(world.next_id);
        world.next_id += 1;
        world.plugged.push(Plugged {
            keyboard: Keyboard {
                id,
                name: names.first().copied().unwrap_or_default().to_owned(),
                names: names.iter().map(|&n| n.to_owned()).collect(),
            },
            down: Vec::new(),
            taken: false,
            awaited: false,
        });
        world.events.push(Event::KeyboardsChanged);
        drop(world);
        self.changed();
        id
    }

    /// Pulls it out. The desktop releases what the keyboard itself held.
    pub fn unplug(&self, id: KeyboardId) {
        let mut world = self.world();
        let Some(at) = world.plugged.iter().position(|p| p.keyboard.id == id) else {
            return;
        };
        let gone = world.plugged.remove(at);
        if gone.taken {
            let at = world.now;
            let keyboard = id;
            world.events.push(Event::Unplugged { at, keyboard });
        } else {
            world.release(&gone.down);
        }
        world.events.push(Event::KeyboardsChanged);
        drop(world);
        self.changed();
    }

    /// Somebody presses or releases a key. Pressing one that is down, or
    /// releasing one that is not, does nothing.
    pub fn key(&self, id: KeyboardId, key: Key, press: bool) {
        let mut world = self.world();
        let at = world.now;
        let Some(plugged) = world.plugged.iter_mut().find(|p| p.keyboard.id == id) else {
            return;
        };
        if plugged.down.contains(&key) == press {
            return;
        }
        if press {
            plugged.down.push(key);
        } else {
            plugged.down.retain(|k| *k != key);
        }
        let ready = plugged.awaited && plugged.down.is_empty();
        let taken = plugged.taken;
        world.say(at, id, taken, Signal::Key { key, press });
        if ready {
            world.events.push(Event::Ready(id));
        }
        drop(world);
        self.changed();
    }

    /// The keyboard says something that is not a named key.
    pub fn other(&self, id: KeyboardId, signal: Signal) {
        let mut world = self.world();
        let at = world.now;
        let taken = |p: &Plugged| p.keyboard.id == id && p.taken;
        let taken = world.plugged.iter().any(taken);
        world.say(at, id, taken, signal);
        drop(world);
        self.changed();
    }

    /// From now on taking a keyboard fails (`None`: works again).
    pub fn refuse(&self, why: Option<&str>) {
        self.world().refuse = why.map(str::to_owned);
    }

    /// Another keyrx uses the keyboards, or not any more.
    pub fn another_keyrx(&self, there: bool) {
        self.world().another = there;
    }

    #[must_use]
    pub fn is_taken(&self, id: KeyboardId) -> bool {
        let world = self.world();
        let mut plugged = world.plugged.iter();
        plugged.any(|p| p.keyboard.id == id && p.taken)
    }

    /// Everything the desktop got since the last call.
    #[must_use]
    pub fn typed(&self) -> Vec<(Micros, Signal)> {
        std::mem::take(&mut self.world().desktop)
    }

    /// The same, only named keys.
    #[must_use]
    pub fn typed_keys(&self) -> Vec<(Key, bool)> {
        let keys = self.typed().into_iter().filter_map(|(_, s)| match s {
            Signal::Key { key, press } => Some((key, press)),
            _ => None,
        });
        keys.collect()
    }
}

impl World {
    /// The desktop or the host hears it, whoever has the keyboard.
    fn say(&mut self, at: Micros, keyboard: KeyboardId, taken: bool, signal: Signal) {
        if taken {
            self.events.push(Event::Input {
                at,
                keyboard,
                signal,
            });
        } else {
            self.desktop.push((at, signal));
        }
    }

    fn release(&mut self, keys: &[Key]) {
        for &key in keys {
            let press = false;
            self.desktop.push((self.now, Signal::Key { key, press }));
        }
    }
}

/// Ends the whole test program when it is not dropped within some minutes. A
/// test that waits for something that never comes would else stop every other.
#[derive(Debug)]
pub struct Limit {
    _until_dropped: Sender<()>,
}

/// The longest test measures for a bit more than a minute.
const TEST: Duration = Duration::from_secs(240);

impl Default for Limit {
    fn default() -> Self {
        Self::new()
    }
}

impl Limit {
    #[must_use]
    pub fn new() -> Self {
        let test = std::thread::current().name().map(str::to_owned);
        let (guard, dropped) = channel::<()>();
        std::thread::spawn(move || {
            if dropped.recv_timeout(TEST) == Err(RecvTimeoutError::Timeout) {
                eprintln!("the test {test:?} takes longer than {TEST:?}");
                std::process::abort();
            }
        });
        Self {
            _until_dropped: guard,
        }
    }
}

/// What the desktop believes to be down after `typed`.
#[must_use]
pub fn left_down(typed: &[(Micros, Signal)]) -> Vec<Signal> {
    let mut down: Vec<Signal> = Vec::new();
    for &(_, signal) in typed {
        let (this, press) = match signal {
            Signal::Key { key, press } => (Signal::Key { key, press: true }, press),
            Signal::Unnamed { code, state } => {
                let state_down = State::Down;
                let this = Signal::Unnamed {
                    code,
                    state: state_down,
                };
                (this, state != State::Up)
            }
            Signal::Motion { .. } => continue,
        };
        down.retain(|d| *d != this);
        if press {
            down.push(this);
        }
    }
    down
}

impl Os for Computer {
    fn now(&self) -> Micros {
        Self::now(self)
    }

    fn waker(&self) -> Waker {
        let this = self.clone();
        Arc::new(move || {
            this.world().woken = true;
            this.changed();
        })
    }

    fn keyboards(&mut self) -> Result<Vec<Keyboard>, OsError> {
        let world = self.world();
        Ok(world.plugged.iter().map(|p| p.keyboard.clone()).collect())
    }

    fn claim(&mut self, _: KeyboardId) -> Result<bool, Reason> {
        Ok(!self.world().another)
    }

    fn take(&mut self, id: KeyboardId) -> Result<Taken, Reason> {
        let mut world = self.world();
        if let Some(why) = &world.refuse {
            return Err(Reason::other(why.as_str()));
        }
        let plugged = world.plugged.iter_mut().find(|p| p.keyboard.id == id);
        let plugged = plugged.ok_or(Reason::Gone)?;
        plugged.taken = plugged.down.is_empty();
        plugged.awaited = !plugged.taken;
        Ok(if plugged.taken {
            Taken::Yes
        } else {
            Taken::KeysDown
        })
    }

    fn let_go(&mut self, id: KeyboardId) -> Vec<(Micros, Signal)> {
        let mut world = self.world();
        let mut last = Vec::new();
        world.events.retain(|event| match *event {
            Event::Input {
                at,
                keyboard,
                signal,
            } if keyboard == id => {
                last.push((at, signal));
                false
            }
            _ => true,
        });
        if let Some(p) = world.plugged.iter_mut().find(|p| p.keyboard.id == id) {
            (p.taken, p.awaited) = (false, false);
        }
        last
    }

    fn wait(&mut self, until: Option<Micros>, events: &mut Vec<Event>) -> Result<Micros, OsError> {
        loop {
            let mut world = self.world();
            let due = until.is_some_and(|until| until <= world.now);
            if !world.events.is_empty() || world.woken || due || self.since.is_none() {
                world.woken = false;
                events.append(&mut world.events);
                return Ok(world.now);
            }
            let most = until.map_or(1_000_000, |until| until - world.now);
            let waited = self
                .world
                .1
                .wait_timeout(world, Duration::from_micros(most));
            drop(waited);
        }
    }

    fn send(&mut self, signals: &[Signal]) -> Result<(), OsError> {
        let mut world = self.world();
        let now = world.now;
        world.desktop.extend(signals.iter().map(|&s| (now, s)));
        Ok(())
    }
}
