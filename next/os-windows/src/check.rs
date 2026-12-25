//! Safety layer 7: is the hook still there?
//!
//! Windows removes a hook that answered too late and tells nobody. When
//! somebody uses the computer and the hook hears nothing for a while, keyrx
//! sends a key that nobody has. The hook sees and stops it, or it is gone and
//! is set again. Without use there is no question, so the computer can go to
//! sleep.

use keyrx_engine::Micros;

/// Between two looks.
pub const EVERY: Micros = 3_000_000;
/// The hook sees what is sent before `SendInput` returns; this is generous.
const ANSWER: Micros = 500_000;

/// What is known at one moment.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Facts {
    pub now: Micros,
    /// Goes up with every key the hook sees, questions too.
    pub seen: u64,
    /// Changes with every use of keyboard or mouse.
    pub used: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Todo {
    Nothing,
    Ask,
    SetAgain,
}

#[derive(Debug, Default)]
pub struct Check {
    before: Option<Facts>,
    asked: Option<Facts>,
}

impl Check {
    /// The hook was set, taken away, or keys cannot be seen now.
    pub fn restart(&mut self) {
        *self = Self::default();
    }

    /// When to look again.
    #[must_use]
    pub fn next(&self) -> Option<Micros> {
        let asked = self.asked.map(|asked| asked.now + ANSWER);
        asked.or(self.before.map(|before| before.now + EVERY))
    }

    pub fn look(&mut self, facts: Facts) -> Todo {
        if let Some(asked) = self.asked {
            if facts.seen != asked.seen {
                self.asked = None;
                self.before = Some(facts);
            } else if facts.now >= asked.now + ANSWER {
                self.restart();
                return Todo::SetAgain;
            }
            return Todo::Nothing;
        }
        let Some(before) = self.before else {
            self.before = Some(facts);
            return Todo::Nothing;
        };
        if facts.now < before.now + EVERY {
            return Todo::Nothing;
        }
        self.before = Some(facts);
        if facts.used != before.used && facts.seen == before.seen {
            self.asked = Some(facts);
            return Todo::Ask;
        }
        Todo::Nothing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: Micros, seen: u64, used: u32) -> Facts {
        let now = ms * 1_000;
        Facts { now, seen, used }
    }

    #[test]
    fn it_asks_only_when_somebody_is_there_and_the_hook_is_silent() {
        let mut check = Check::default();
        assert_eq!(check.look(at(0, 5, 1)), Todo::Nothing);
        assert_eq!(check.next(), Some(3_000_000));
        assert_eq!(check.look(at(3_000, 5, 1)), Todo::Nothing, "nobody there");
        assert_eq!(check.look(at(6_000, 9, 2)), Todo::Nothing, "it hears keys");
        assert_eq!(check.look(at(8_999, 9, 3)), Todo::Nothing, "too early");
        assert_eq!(check.look(at(9_000, 9, 3)), Todo::Ask);
        assert_eq!(check.next(), Some(9_500_000));
    }

    #[test]
    fn an_answer_is_enough_and_silence_sets_it_again() {
        let mut check = Check::default();
        check.look(at(0, 5, 1));
        assert_eq!(check.look(at(3_000, 5, 2)), Todo::Ask);
        assert_eq!(check.look(at(3_001, 6, 2)), Todo::Nothing);
        assert_eq!(check.look(at(6_001, 6, 3)), Todo::Ask);
        assert_eq!(check.look(at(6_400, 6, 3)), Todo::Nothing, "not yet");
        assert_eq!(check.look(at(6_501, 6, 3)), Todo::SetAgain);
        assert_eq!(check.look(at(6_502, 6, 3)), Todo::Nothing, "from the start");
    }
}
