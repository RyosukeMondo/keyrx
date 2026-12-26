//! A pretend Mac in memory, for tests: keyboards, a tap, and programs that
//! believe what events say.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use keyrx_engine::{Key, Micros};
use keyrx_host::os::{OsError, Waker};

use crate::borrow::{borrowed, returned, Mapped};
use crate::events::{Raw, What};
use crate::front::Front;
use crate::gate::Verdict;
use crate::keys::{
    Meaning, Place, CAPS_LOCK, CAPS_LOCK_IS_ON, FN, FN_IS_DOWN, HENKAN, KATAKANA_HIRAGANA, MEDIA,
    MUHENKAN,
};
use crate::machine::{Codes, Machine, Press};
use crate::roster::Plugged;
use crate::sight::View;

/// What a program got.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Typed {
    pub place: Place,
    pub down: bool,
    pub again: bool,
    pub flags: u64,
    pub layout: i64,
}

#[derive(Debug)]
struct Board {
    plugged: Plugged,
    pc: bool,
    mapped: Mapped,
}

#[derive(Debug, Default)]
struct World {
    now: Micros,
    tapped: bool,
    view: View,
    /// Events do not say which keyboard they are from.
    nameless: bool,
    boards: Vec<Board>,
    /// Keys that hands hold, and on which keyboard.
    hands: Vec<(u64, Place)>,
    typed: Vec<Typed>,
    /// Keys that the programs believe to be down.
    down: Vec<Place>,
    another: bool,
}

/// Clones are the same computer.
#[derive(Clone, Debug, Default)]
pub struct Mac {
    world: Arc<Mutex<World>>,
    pub front: Arc<Front>,
}

/// As on a new Mac.
pub const DELAY: Micros = 500_000;
pub const INTERVAL: Micros = 83_333;

impl World {
    fn arrive(&mut self, typed: Typed) {
        self.typed.push(typed);
        self.down.retain(|place| *place != typed.place);
        if typed.down && typed.place != CAPS_LOCK {
            self.down.push(typed.place);
        }
    }

    fn flags(&self) -> u64 {
        let hands = self.hands.iter().filter_map(|(_, place)| place.modifier());
        let lamp = if self.view.caps_lock {
            CAPS_LOCK_IS_ON
        } else {
            0
        };
        let fn_key = if self.hands.iter().any(|(_, place)| *place == FN) {
            FN_IS_DOWN
        } else {
            0
        };
        hands.fold(lamp | fn_key, |all, one| all | one)
    }
}

/// The code that comes for a key; `None`: macOS throws it away.
fn code_of(place: Place, meaning: Meaning) -> Option<u16> {
    let japanese = |code| meaning.japanese_is_borrowed.then_some(code);
    match place {
        CAPS_LOCK if meaning.caps_is_borrowed => Some(0x5A),
        HENKAN => japanese(0x50),
        MUHENKAN => japanese(0x4F),
        KATAKANA_HIRAGANA => japanese(0x40),
        place => place.code(),
    }
}

impl Mac {
    fn world(&self) -> MutexGuard<'_, World> {
        self.world.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn pass(&self, time: Micros) {
        self.world().now += time;
    }

    /// `pc`: not made by Apple.
    pub fn plug(&self, sender: u64, name: &str, pc: bool) {
        self.world().boards.push(Board {
            plugged: Plugged {
                sender,
                names: vec![name.into()],
                meaning: Meaning::default(),
            },
            pc,
            mapped: Mapped::default(),
        });
        self.front.plugged();
    }

    pub fn unplug(&self, sender: u64) {
        self.world().boards.retain(|b| b.plugged.sender != sender);
        self.front.plugged();
    }

    /// Changes what macOS says when it is asked.
    pub fn view(&self, change: impl FnOnce(&mut View)) {
        change(&mut self.world().view);
    }

    /// The computer sleeps: time passes, but not for programs.
    pub fn nap(&self, time: Micros) {
        self.view(|view| view.slept += time);
    }

    pub fn nameless(&self) {
        self.world().nameless = true;
    }

    pub fn another_keyrx(&self, is_there: bool) {
        self.world().another = is_there;
    }

    /// What is set for the keys of a keyboard, as the user would find it.
    #[must_use]
    pub fn mapped(&self, sender: u64) -> usize {
        let world = self.world();
        let board = world.boards.iter().find(|b| b.plugged.sender == sender);
        board.map_or(0, |board| board.mapped.pairs.len())
    }

    #[must_use]
    pub fn is_tapped(&self) -> bool {
        self.world().tapped
    }

    /// Somebody presses or releases a key of this keyboard.
    pub fn key(&self, sender: u64, place: Place, down: bool) {
        self.stroke(sender, place, down, false);
    }

    /// It is released, but macOS says nothing.
    pub fn hand_goes_silently(&self, sender: u64, place: Place) {
        let mut world = self.world();
        world.hands.retain(|held| *held != (sender, place));
    }

    /// The keyboard repeats a key that is held.
    pub fn repeat(&self, sender: u64, place: Place) {
        self.stroke(sender, place, true, true);
    }

    fn stroke(&self, sender: u64, place: Place, down: bool, again: bool) {
        let mut world = self.world();
        world.hands.retain(|held| *held != (sender, place));
        if down {
            world.hands.push((sender, place));
        }
        let board = world.boards.iter().find(|b| b.plugged.sender == sender);
        let meaning = board.map_or_else(Meaning::default, |b| b.plugged.meaning);
        if place == CAPS_LOCK && !meaning.caps_is_borrowed {
            // It says only that the lamp has changed.
            if !down {
                return;
            }
            world.view.caps_lock = !world.view.caps_lock;
        }
        let Some(code) = code_of(place, meaning) else {
            return;
        };
        let what = if place.is_media() {
            What::Media {
                number: place.0 & !MEDIA,
                down,
                again,
            }
        } else if place.modifier().is_some() || place == FN || code == CAPS_LOCK.0 {
            What::Modifier { code }
        } else {
            What::Key { code, down, again }
        };
        let raw = Raw {
            sender: if world.nameless { 0 } else { sender },
            what,
            flags: world.flags() | place.own_flags(),
            layout: sender.cast_signed(),
            by_program: false,
        };
        let hidden = world.view.is_blind() || !world.view.tap_works;
        let (sees, now) = (world.tapped && !hidden, world.now);
        drop(world);
        if !sees || self.front.see(&raw, || now) == Verdict::Pass {
            let place = Place::of_code(code, Meaning::default());
            self.world().arrive(Typed {
                place,
                down,
                again,
                flags: raw.flags,
                layout: raw.layout,
            });
        }
    }

    /// A click, with the modifiers its program sees.
    #[must_use]
    pub fn click(&self) -> u64 {
        let (tapped, flags) = {
            let world = self.world();
            (world.tapped, world.flags())
        };
        if tapped {
            self.front.flags(flags)
        } else {
            flags
        }
    }

    /// What the programs got since the last call.
    #[must_use]
    pub fn typed(&self) -> Vec<Typed> {
        std::mem::take(&mut self.world().typed)
    }

    /// What the programs believe to be down.
    #[must_use]
    pub fn held(&self) -> Vec<Place> {
        self.world().down.clone()
    }

    /// Like `+A -A`; `~A` is a repeat.
    #[must_use]
    pub fn text(&self) -> String {
        let word = |typed: Typed| {
            let sign = match (typed.down, typed.again) {
                (true, true) => '~',
                (true, false) => '+',
                (false, _) => '-',
            };
            let name = typed.place.key().and_then(Key::name);
            format!("{sign}{}", name.unwrap_or("?"))
        };
        let typed = self.typed().into_iter().map(word);
        typed.collect::<Vec<_>>().join(" ")
    }
}

impl Machine for Mac {
    fn now(&self) -> Micros {
        self.world().now
    }

    fn waker(&self) -> Waker {
        Arc::new(|| {})
    }

    /// Time moves only by [`Mac::pass`].
    fn sleep(&mut self, _: Option<Micros>) {}

    fn tap(&mut self, on: bool) -> Result<(), OsError> {
        let mut world = self.world();
        if on && !world.view.allowed {
            return Err(OsError("not allowed".into()));
        }
        world.tapped = on;
        world.view.tap_works = true;
        Ok(())
    }

    fn look(&mut self) -> View {
        self.world().view.clone()
    }

    fn keyboards(&mut self, codes: &Codes) -> Vec<Plugged> {
        let mut world = self.world();
        for board in &mut world.boards {
            let (pairs, meaning) = match codes {
                Codes::Untouched => continue,
                Codes::Borrowed(on) if on.contains(&board.plugged.sender) => {
                    borrowed(&board.mapped, board.pc)
                }
                Codes::Own | Codes::Borrowed(_) => (returned(&board.mapped), Meaning::default()),
            };
            board.mapped.pairs = pairs;
            board.plugged.meaning = Meaning {
                pc: board.pc,
                ..meaning
            };
        }
        world.boards.iter().map(|b| b.plugged.clone()).collect()
    }

    fn send(&mut self, presses: &[Press]) {
        let mut world = self.world();
        for press in presses {
            let code = press.place.code().unwrap_or_default();
            world.arrive(Typed {
                place: Place::of_code(code, Meaning::default()),
                down: press.down,
                again: press.again,
                flags: press.flags,
                layout: press.layout,
            });
        }
    }

    fn switch_caps_lock(&mut self) -> bool {
        let mut world = self.world();
        world.view.caps_lock = !world.view.caps_lock;
        world.view.caps_lock
    }

    fn down(&self) -> Vec<Place> {
        self.world().hands.iter().map(|(_, place)| *place).collect()
    }

    fn repeats(&self) -> (Micros, Micros) {
        (DELAY, INTERVAL)
    }

    fn claim(&mut self) -> Result<bool, OsError> {
        Ok(!self.world().another)
    }

    fn unclaim(&mut self) {}
}
