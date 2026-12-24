//! Runs a recording through the engine again.

use std::sync::Arc;

use keyrx_engine::{Decision, DeviceId, Emit, Engine, Keymap, Micros, Observer};

use crate::recording::{Event, Recording};

/// One call into the engine and what it did.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Handled {
    /// The key event, or `None` when only time passed.
    pub event: Option<Event>,
    pub sent: Vec<Emit>,
    pub decisions: Vec<(Micros, DeviceId, Decision)>,
}

#[derive(Default)]
struct Log(Vec<(Micros, DeviceId, Decision)>);

impl Observer for Log {
    const ON: bool = true;
    fn note(&mut self, at: Micros, device: DeviceId, decision: Decision) {
        self.0.push((at, device, decision));
    }
}

/// Types `recording` with `keymap`: the one it was recorded with, or another
/// to see what would change. Ends once every waiting decision is made.
#[must_use]
pub fn replay(recording: &Recording, keymap: &Arc<Keymap>) -> Vec<Handled> {
    replay_until(recording, keymap, Micros::MAX)
}

/// Like [`replay`], but stops at `now`: keys that still wait then stay
/// undecided. For a recording that is still being made.
#[must_use]
pub fn replay_until(recording: &Recording, keymap: &Arc<Keymap>, now: Micros) -> Vec<Handled> {
    let mut engine = Engine::new(Arc::clone(keymap));
    for names in &recording.keyboards {
        engine.attach(names.clone());
    }
    let mut handled = Vec::new();
    for event in &recording.events {
        advance(&mut engine, event.at, &mut handled);
        let (mut sent, mut log) = (Vec::new(), Log::default());
        let device = DeviceId(event.keyboard);
        engine.key(
            event.at,
            device,
            event.key,
            event.press,
            &mut sent,
            &mut log,
        );
        handled.push(Handled {
            event: Some(*event),
            sent,
            decisions: log.0,
        });
    }
    advance(&mut engine, now, &mut handled);
    handled
}

fn advance(engine: &mut Engine, until: Micros, handled: &mut Vec<Handled>) {
    while let Some(due) = engine.next_deadline().filter(|&due| due <= until) {
        let (mut sent, mut log) = (Vec::new(), Log::default());
        engine.advance(due, &mut sent, &mut log);
        handled.push(Handled {
            event: None,
            sent,
            decisions: log.0,
        });
    }
}
