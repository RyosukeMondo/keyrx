//! Recording has to be confirmed on the keyboard itself.
//!
//! Any program of the user can reach the control socket, but only the service
//! reads a keyboard that it holds, so no program can press these keys. Two keys
//! that nobody holds together by chance: a program that asked again and again
//! would else only have to wait until Enter is held for another reason. Both
//! are on every keyboard and mean the same in every layout.

use keyrx_engine::{Key, Micros};

use crate::orders::{Owner, RecordNews, TellRecord};
use crate::os::KeyboardId;
use crate::protocol::Refused;

pub const KEYS: [Key; 2] = [Key(0x201), Key(0x204)];
/// How long both have to be down.
pub const HOLD: Micros = 1_000_000;
/// How long the service waits for them.
pub const WAIT: Micros = 15_000_000;
/// One of them alone is typed as usual after this time.
const TOGETHER: Micros = 300_000;

type Press = (Micros, KeyboardId, Key);

/// Somebody asked to record.
pub struct Confirm {
    pub owner: Owner,
    pub until: Micros,
    tell: TellRecord,
    /// Presses that may belong to it and were not typed yet.
    kept: Vec<Press>,
}

/// What to do with a key.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Verdict {
    /// Type these first, then the key.
    Pass(Vec<(KeyboardId, Key)>),
    /// Type nothing now.
    Keep,
}

/// What a moment brings.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Outcome {
    Waits,
    /// These were held on their own and are typed now.
    Pass(Vec<(KeyboardId, Key)>),
    /// Record. These are never typed, nor is their release.
    Confirmed(Vec<(KeyboardId, Key)>),
    TimeUp(Vec<(KeyboardId, Key)>),
}

impl Confirm {
    pub fn new(now: Micros, owner: Owner, tell: TellRecord) -> Self {
        tell(RecordNews::Waits);
        Self {
            owner,
            until: now.saturating_add(WAIT),
            tell,
            kept: Vec::new(),
        }
    }

    pub fn refuse(self, why: Refused) {
        (self.tell)(RecordNews::Refused(why));
    }

    pub fn began(self) {
        (self.tell)(RecordNews::Began);
    }

    /// `alone`: no other key is down.
    pub fn see(
        &mut self,
        at: Micros,
        keyboard: KeyboardId,
        key: Key,
        press: bool,
        alone: bool,
    ) -> Verdict {
        let new = self.kept.iter().all(|k| k.2 != key);
        if press && alone && new && KEYS.contains(&key) {
            self.kept.push((at, keyboard, key));
            return Verdict::Keep;
        }
        Verdict::Pass(self.give())
    }

    /// The keys that were kept, in the order they were pressed.
    pub fn give(&mut self) -> Vec<(KeyboardId, Key)> {
        self.kept.drain(..).map(|(_, id, key)| (id, key)).collect()
    }

    pub fn deadline(&self) -> Micros {
        let both = self.kept.len() == KEYS.len();
        let after = if both { HOLD } else { TOGETHER };
        let last = self.kept.last().map(|k| k.0.saturating_add(after));
        // Begun in time is in time.
        last.map_or(
            self.until,
            |last| {
                if both {
                    last
                } else {
                    last.min(self.until)
                }
            },
        )
    }

    pub fn time(&mut self, now: Micros) -> Outcome {
        if now < self.deadline() {
            Outcome::Waits
        } else if self.kept.len() == KEYS.len() {
            Outcome::Confirmed(self.give())
        } else if now >= self.until {
            Outcome::TimeUp(self.give())
        } else {
            Outcome::Pass(self.give())
        }
    }
}
