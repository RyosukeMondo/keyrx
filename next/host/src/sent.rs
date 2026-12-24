//! Safety layer 6: what the computer believes to be down.

use crate::os::{Signal, State};

/// Follows every signal that is sent, so that everything can be released.
#[derive(Debug, Default)]
pub struct Sent(Vec<Signal>);

impl Sent {
    /// `signal` is about to be sent.
    pub fn note(&mut self, signal: Signal) {
        let (down, press) = match signal {
            Signal::Key { key, press } => (Signal::Key { key, press: true }, press),
            Signal::Unnamed { code, state } => {
                let down = Signal::Unnamed {
                    code,
                    state: State::Down,
                };
                (down, state != State::Up)
            }
            Signal::Motion { .. } => return,
        };
        self.0.retain(|s| *s != down);
        if press {
            self.0.push(down);
        }
    }

    /// The releases that leave nothing down, last pressed first.
    pub fn release_all(&mut self) -> Vec<Signal> {
        let up = |down| match down {
            Signal::Key { key, .. } => Signal::Key { key, press: false },
            Signal::Unnamed { code, .. } => Signal::Unnamed {
                code,
                state: State::Up,
            },
            motion @ Signal::Motion { .. } => motion,
        };
        self.0.drain(..).rev().map(up).collect()
    }
}
