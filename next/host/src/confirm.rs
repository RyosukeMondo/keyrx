//! Recording has to be confirmed on the keyboard itself.
//!
//! Any program of the user can reach the control socket, but only the service
//! reads a keyboard that it holds, so no program can press these keys. Two keys
//! that nobody holds together by chance: a program that asked again and again
//! would else only have to wait until Enter is held for another reason. Both
//! are on every keyboard and mean the same in every layout.

use keyrx_engine::{Key, Micros};

use crate::orders::{Asker, Owner, RecordNews, TellRecord};
use crate::os::KeyboardId;
use crate::protocol::Refused;

pub const KEYS: [Key; 2] = [Key(0x201), Key(0x204)];
/// How long both have to be down.
pub const HOLD: Micros = 1_000_000;
/// How long the service waits for them.
pub const WAIT: Micros = 15_000_000;
/// One of them alone is typed as usual after this time.
const TOGETHER: Micros = 300_000;

/// The service says after this time that no notice is on the screen.
const NOTICE: Micros = 1_000_000;

/// When a key went down, where, and which.
pub type Press = (Micros, KeyboardId, Key);

/// Somebody asked to record.
pub struct Confirm {
    pub owner: Owner,
    /// The program, for the notice.
    pub program: String,
    pub japanese: bool,
    pub until: Micros,
    tell: TellRecord,
    /// The program was told that it has to wait, or will be at this time.
    say_by: Option<Micros>,
    /// Presses that may belong to it and were not typed yet.
    kept: Vec<Press>,
}

/// What to do with a key.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Verdict {
    /// Type these first, then the key.
    Pass(Vec<Press>),
    /// Type nothing now.
    Keep,
}

/// What a moment brings.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Outcome {
    Waits,
    /// These were held on their own and are typed now.
    Pass(Vec<Press>),
    /// Record. These are never typed, nor is their release.
    Confirmed(Vec<Press>),
    TimeUp(Vec<Press>),
}

impl Confirm {
    pub fn new(now: Micros, asker: Asker, tell: TellRecord) -> Self {
        Self {
            owner: asker.owner,
            program: asker.program,
            japanese: asker.japanese,
            until: now.saturating_add(WAIT),
            tell,
            say_by: Some(now.saturating_add(NOTICE)),
            kept: Vec::new(),
        }
    }

    /// Tells the program once what it waits for, before anything else.
    pub fn say(&mut self, notice: bool) {
        if self.say_by.take().is_some() {
            (self.tell)(RecordNews::Waits { notice });
        }
    }

    pub fn refuse(mut self, why: Refused) {
        self.say(false);
        (self.tell)(RecordNews::Refused(why));
    }

    /// Returns the way to tell of the end.
    pub fn began(mut self, seconds: f64) -> TellRecord {
        self.say(false);
        (self.tell)(RecordNews::Began { seconds });
        self.tell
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
    pub fn give(&mut self) -> Vec<Press> {
        std::mem::take(&mut self.kept)
    }

    /// Since when a key is kept. Until it is decided whose key that is, time
    /// must not go on for the rules: a key that turns into another one after
    /// 200 ms counts from here.
    pub fn kept_since(&self) -> Option<Micros> {
        self.kept.first().map(|k| k.0)
    }

    /// When [`Confirm::time`] has something to do.
    pub fn deadline(&self) -> Micros {
        let due = self.due();
        self.say_by.map_or(due, |say| say.min(due))
    }

    fn due(&self) -> Micros {
        let both = self.kept.len() == KEYS.len();
        match self.kept.last() {
            None => self.until,
            // Begun in time is in time.
            Some(last) if both => last.0.saturating_add(HOLD),
            Some(last) => last.0.saturating_add(TOGETHER).min(self.until),
        }
    }

    pub fn time(&mut self, now: Micros) -> Outcome {
        if self.say_by.is_some_and(|say| say <= now) {
            self.say(false);
        }
        if now < self.due() {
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

/// How long nobody may ask again after a question that was not confirmed. A
/// program that asks again and again would else sit in the way of Enter and
/// Space all day, or wait until somebody gives in.
#[derive(Debug, Default)]
pub struct Rest {
    refused: u32,
    until: Micros,
}

/// After the first refusal. It doubles with each one.
const FIRST_REST: Micros = 2_000_000;
const LONGEST_REST: Micros = 300_000_000;
/// All is forgotten when nobody asked for this long.
const FORGOTTEN: Micros = 900_000_000;

impl Rest {
    /// How much longer nobody may ask.
    pub fn left(&self, now: Micros) -> Option<Micros> {
        self.until.checked_sub(now).filter(|left| *left > 0)
    }

    pub fn refused(&mut self, now: Micros) {
        if now >= self.until.saturating_add(FORGOTTEN) {
            self.refused = 0;
        }
        let rest = FIRST_REST << self.refused.min(10);
        self.refused = self.refused.saturating_add(1);
        self.until = now.saturating_add(rest.min(LONGEST_REST));
    }

    pub fn agreed(&mut self) {
        *self = Self::default();
    }
}
