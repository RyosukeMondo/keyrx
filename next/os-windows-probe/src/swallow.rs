//! Decides for each stroke whether the hook lets it pass, stops it, or ends
//! the run. No clock and no Windows in here, so the way out can be tested.

use crate::stroke::Stroke;
use crate::Micros;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Pass,
    /// Stop the key and send it again.
    Resend,
    /// Both Ctrl and Esc: let the key pass and end the run.
    Quit,
}

#[derive(Default)]
pub struct Swallow {
    /// Stop keys before this time; `None` never.
    until: Option<Micros>,
    left_ctrl: bool,
    right_ctrl: bool,
    /// Keys whose press was sent again and not yet released.
    held: Vec<Stroke>,
    quit: bool,
}

impl Swallow {
    #[must_use]
    pub fn new(until: Option<Micros>) -> Self {
        Self {
            until,
            ..Self::default()
        }
    }

    pub fn act(&mut self, now: Micros, stroke: Stroke) -> Act {
        if stroke.is_left_ctrl() {
            self.left_ctrl = stroke.down;
        }
        if stroke.is_right_ctrl() {
            self.right_ctrl = stroke.down;
        }
        if stroke.is_escape() && stroke.down && self.left_ctrl && self.right_ctrl {
            self.quit = true;
            return Act::Quit;
        }
        let at = self.held.iter().position(|s| *s == stroke.released());
        if !stroke.down {
            // The release follows its press, also after the end.
            return match at {
                Some(at) => {
                    self.held.remove(at);
                    Act::Resend
                }
                None => Act::Pass,
            };
        }
        let on = !self.quit && self.until.is_some_and(|until| now < until);
        if stroke.sendable().is_none() || !(on || at.is_some()) {
            return Act::Pass;
        }
        if at.is_none() {
            self.held.push(stroke.released());
        }
        Act::Resend
    }

    /// Releases still to send when the hook is removed.
    #[must_use]
    pub fn held(&self) -> &[Stroke] {
        &self.held
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT: u16 = 0x1d;
    const RIGHT: u16 = 0x11d;
    const ESC: u16 = 0x01;
    const KEY: u16 = 0x1e;

    fn run(swallow: &mut Swallow, strokes: &[(Micros, u16, bool)]) -> Vec<Act> {
        let one = |(at, key, down): &(Micros, u16, bool)| swallow.act(*at, Stroke::of(*key, *down));
        strokes.iter().map(one).collect()
    }

    #[test]
    fn without_a_time_every_key_passes() {
        let mut s = Swallow::new(None);
        let acts = run(&mut s, &[(0, KEY, true), (1, KEY, false)]);
        assert_eq!(acts, [Act::Pass, Act::Pass]);
    }

    #[test]
    fn it_ends_by_itself_and_never_splits_a_press_from_its_release() {
        let mut s = Swallow::new(Some(100));
        let acts = run(
            &mut s,
            &[(50, KEY, true), (150, KEY, false), (160, KEY, true)],
        );
        assert_eq!(acts, [Act::Resend, Act::Resend, Act::Pass]);
        assert!(s.held().is_empty());
    }

    #[test]
    fn a_key_held_before_the_start_passes_its_release() {
        let mut s = Swallow::new(Some(100));
        assert_eq!(run(&mut s, &[(1, KEY, false)]), [Act::Pass]);
    }

    #[test]
    fn both_ctrl_and_escape_end_it_at_once() {
        let mut s = Swallow::new(Some(1_000));
        let acts = run(
            &mut s,
            &[
                (1, LEFT, true),
                (2, RIGHT, true),
                (3, ESC, true),
                (4, KEY, true),
                (5, LEFT, false),
            ],
        );
        assert_eq!(acts.get(2), Some(&Act::Quit));
        assert_eq!(acts.get(3), Some(&Act::Pass));
        assert_eq!(acts.get(4), Some(&Act::Resend));
        assert_eq!(s.held().len(), 1, "right Ctrl is still to be released");
    }

    #[test]
    fn one_ctrl_is_not_enough() {
        let mut s = Swallow::new(Some(1_000));
        let acts = run(
            &mut s,
            &[
                (1, LEFT, true),
                (2, RIGHT, true),
                (3, RIGHT, false),
                (4, ESC, true),
            ],
        );
        assert!(!acts.contains(&Act::Quit));
    }

    #[test]
    fn a_key_that_cannot_be_sent_again_passes() {
        let mut s = Swallow::new(Some(1_000));
        assert_eq!(run(&mut s, &[(1, 0x45, true)]), [Act::Pass]);
    }
}
