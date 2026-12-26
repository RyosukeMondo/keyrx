//! How a keyboard changes hands, both ways, without a key that stays down.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use evdev::InputEvent;
use keyrx_engine::Micros;

use super::{at, held_up, look_at, Input, Moment};
use crate::clock;
use crate::handover::{grab, is_key, missed_before_return, missed_since_grab, ungrab};
use crate::stuck;

/// How often a keyboard is read while the kernel gives it back.
const MEANWHILE: Duration = Duration::from_micros(500);

/// So often in a row the others are given the releases they missed. Each time
/// takes the kernel milliseconds, in which one more key can be typed.
const RELEASES: usize = 5;

impl Input {
    /// Takes it, and reads what was typed until then and after it.
    pub(super) fn grab(
        &mut self,
        mine: &mut Vec<InputEvent>,
        theirs: &mut Vec<InputEvent>,
    ) -> std::io::Result<()> {
        at(Moment::BeforeGrab);
        grab(self.device.fd())?;
        at(Moment::Grabbed);
        self.device.settle();
        let read = self.witness.read_all(theirs);
        let read = read.and_then(|()| self.device.read_all(mine));
        if read.is_err() {
            ungrab(self.device.fd());
        }
        read
    }

    /// Gives it back so that no key stays down for the others: `down` are those
    /// they saw going down. Returns the keys that were pressed and that nobody
    /// else got, in the order of time.
    ///
    /// A key can come up between the last look and the moment when the keyboard
    /// is free. Then it is taken once more. If it is gone, the next question to
    /// it says so.
    pub(super) fn give_back(
        &mut self,
        mut mine: Vec<InputEvent>,
        mut theirs: Vec<InputEvent>,
        mut down: Vec<u16>,
    ) -> Vec<u16> {
        let mut nobodys = Vec::new();
        for left in (0..RELEASES).rev() {
            // Nothing is on its way to the witness, so asking takes nothing.
            let held = self.witness.keys_down().unwrap_or_default();
            let (pressed, since) = self.press(&without(&down, &held), &mut mine);
            at(Moment::BeforeReturn);
            let mut missed = missed_since_grab(std::mem::take(&mut mine), &theirs);
            let (more, seen, released) = self.ungrab(&pressed);
            missed.extend(more);
            stuck::note(&mut down, &seen, &missed);
            let presses = missed.iter().filter(|e| is_key(e) && e.value() == 1);
            nobodys.extend(presses.map(|e| (clock::stamp(e.timestamp()), e.code())));
            let all = missed.iter().chain(&seen);
            nobodys.extend(stuck::swallowed(&pressed, since..released, all));

            // The release of a key that is up now was told, or never will be.
            let Ok(held) = self.device.keys_down() else {
                break;
            };
            self.witness.settle();
            theirs.clear();
            let _ = self.witness.read_all(&mut theirs);
            stuck::note(&mut down, &theirs, &[]);
            self.stuck = without(&down, &held);
            if self.stuck.is_empty() || self.mute || left == 0 {
                break;
            }
            let known = theirs.len();
            if self.grab(&mut mine, &mut theirs).is_err() {
                break;
            }
            stuck::note(&mut down, theirs.get(known..).unwrap_or_default(), &mine);
        }
        nobodys.sort_by_key(|(at, _)| *at);
        nobodys.into_iter().map(|(_, code)| code).collect()
    }

    /// Puts right what a taken keyboard cannot wait with: keys that are down for
    /// the others while it is free. Without this a pause before the next try
    /// would forget them. Returns the keys that nobody else got meanwhile.
    pub(super) fn put_right(&mut self) -> Vec<u16> {
        let read = self.forget_released();
        if read.is_err() || self.stuck.is_empty() || self.mute {
            return Vec::new();
        }
        let (mut mine, mut theirs) = (Vec::new(), Vec::new());
        // A key that is held now can come up while the keyboard is ours.
        let mut down = self.device.keys_down().unwrap_or_default();
        down.retain(|code| !self.stuck.contains(code));
        down.extend(&self.stuck);
        // What was typed until now, the others got.
        let _ = self.device.read_all(&mut Vec::new());
        if self.grab(&mut mine, &mut theirs).is_err() {
            return Vec::new();
        }
        stuck::note(&mut down, &theirs, &mine);
        self.give_back(mine, theirs, down)
    }

    /// Those that came up for the others are not stuck any more.
    pub(super) fn forget_released(&mut self) -> std::io::Result<()> {
        let mut before = Vec::new();
        self.witness.read_all(&mut before)?;
        let released = |code: &u16| before.iter().any(|e| is_key(e) && e.code() == *code);
        self.stuck.retain(|code| !released(code));
        Ok(())
    }

    /// Lets `codes` go down in the name of the keyboard, for us alone. Returns
    /// those that have to come up when it is free, and when they were said.
    fn press(&mut self, codes: &[u16], mine: &mut Vec<InputEvent>) -> (Vec<u16>, Micros) {
        if codes.is_empty() {
            return (Vec::new(), 0);
        }
        at(Moment::BeforePress);
        let _ = self.device.read_all(mine);
        let said = stuck::press(self.device.fd(), codes);
        self.mute = said.is_err();
        let mut read = Vec::new();
        let _ = self.device.read_all(&mut read);
        let pressed = match said {
            Ok(since) => (stuck::take_out(&mut read, codes, since), since),
            Err(_) => (Vec::new(), 0),
        };
        mine.extend(read);
        pressed
    }

    /// Keys that are down for all other programs, and nothing can be done
    /// about it.
    pub fn stuck(&self) -> &[u16] {
        if self.mute {
            &self.stuck
        } else {
            &[]
        }
    }

    /// The keyboard is free at once, but the call takes the kernel many
    /// milliseconds, and it keeps only 64 events for each file. So another
    /// thread reads both meanwhile. The call itself does not wait for a thread:
    /// a key that others saw go down has to come up for them, too.
    ///
    /// The keys in `release` come up for the others as soon as it is free.
    ///
    /// Returns what nobody else got, what the others got, and when the releases
    /// were said.
    pub(super) fn ungrab(&mut self, release: &[u16]) -> (Vec<InputEvent>, Vec<InputEvent>, Micros) {
        let (mut mine, mut theirs) = (Vec::new(), Vec::new());
        let (device, witness) = (&mut self.device, &mut self.witness);
        let (fd, done) = (device.fd(), AtomicBool::new(false));
        let (asked, released) = std::thread::scope(|scope| {
            let read = || {
                while !done.load(Ordering::Acquire) {
                    let read = device.read_all(&mut mine);
                    held_up();
                    if read.and_then(|()| witness.read_all(&mut theirs)).is_err() {
                        break;
                    }
                    std::thread::sleep(MEANWHILE);
                }
            };
            // Without it only a flood of keys would get lost.
            let _ = std::thread::Builder::new().spawn_scoped(scope, read);
            let asked = clock::now();
            ungrab(fd);
            at(Moment::Free);
            let released = stuck::release(fd, release);
            done.store(true, Ordering::Release);
            (asked, released)
        });
        at(Moment::Returned);
        let _ = self.device.read_all(&mut mine);
        held_up();
        self.device.settle();
        let _ = self.witness.read_all(&mut theirs);
        look_at(&mine, &theirs);
        let missed = missed_before_return(mine, &theirs, asked);
        (missed, theirs, released)
    }
}

fn without(codes: &[u16], others: &[u16]) -> Vec<u16> {
    let left = codes.iter().filter(|code| !others.contains(code));
    left.copied().collect()
}
