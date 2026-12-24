//! Makes the events of one keyboard whole.
//!
//! When a reader is slow, the kernel drops what is queued and says so with
//! `SYN_DROPPED`. A release that was in there never comes, and the key would
//! stay down for good. [`Sync`] keeps one promise: for every key, down and up
//! take turns. After a loss it compares what it said with what the kernel says
//! is down now, and says the difference.

use keyrx_engine::Micros;

/// What the kernel sends, as far as it matters.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Raw {
    /// Value 0 is up, 1 down, 2 auto-repeat.
    Key {
        code: u16,
        value: i32,
    },
    Motion {
        axis: u16,
        by: i32,
    },
    /// `SYN_REPORT`: the events before it belong together and are complete.
    Report,
    /// `SYN_DROPPED`: events are missing, and those up to the next report are
    /// useless.
    Dropped,
}

#[derive(Debug, Default)]
pub struct Sync {
    /// Keys that were said to be down.
    down: Vec<u16>,
    /// Waiting for their report.
    packet: Vec<(Micros, Raw)>,
    dropped: bool,
}

impl Sync {
    /// Takes one event. `keys_down` asks the kernel which keys are down; it is
    /// called only after a loss. If the kernel does not know, all are released.
    pub fn take(
        &mut self,
        at: Micros,
        raw: Raw,
        keys_down: impl FnOnce() -> Option<Vec<u16>>,
        out: &mut Vec<(Micros, Raw)>,
    ) {
        match raw {
            Raw::Dropped => self.dropped = true,
            Raw::Report if self.dropped => {
                self.dropped = false;
                self.packet.clear();
                self.compare(at, &keys_down().unwrap_or_default(), out);
            }
            Raw::Report => {
                for (at, raw) in std::mem::take(&mut self.packet) {
                    if self.takes_turns(raw) {
                        out.push((at, raw));
                    }
                }
            }
            raw => self.packet.push((at, raw)),
        }
    }

    /// Whether a key is down, so that a lost release could matter.
    pub fn any_down(&self) -> bool {
        !self.down.is_empty()
    }

    /// Nothing is left to read, and the kernel says these keys are down.
    ///
    /// Under a flood of events the kernel was seen to lose the last ones
    /// without a mark. Asking also empties the queue of key events, so what is
    /// missing here has to be said in both directions.
    pub fn compare_when_idle(
        &mut self,
        at: Micros,
        keys_down: &[u16],
        out: &mut Vec<(Micros, Raw)>,
    ) {
        if !self.dropped && self.packet.is_empty() {
            self.compare(at, keys_down, out);
        }
    }

    fn takes_turns(&mut self, raw: Raw) -> bool {
        let Raw::Key { code, value } = raw else {
            return true;
        };
        let is_down = self.down.contains(&code);
        match value {
            1 if !is_down => self.down.push(code),
            0 if is_down => self.down.retain(|c| *c != code),
            // Repeated by the kernel while the key is down.
            2 => return is_down,
            _ => return false,
        }
        true
    }

    fn compare(&mut self, at: Micros, keys_down: &[u16], out: &mut Vec<(Micros, Raw)>) {
        let stale = self.down.iter().filter(|c| !keys_down.contains(c));
        let missed = keys_down.iter().filter(|c| !self.down.contains(c));
        let key = |value| move |&code: &u16| (at, Raw::Key { code, value });
        out.extend(stale.map(key(0)));
        out.extend(missed.map(key(1)));
        self.down = keys_down.to_vec();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: u16 = 30;
    const B: u16 = 48;

    fn key(code: u16, value: i32) -> Raw {
        Raw::Key { code, value }
    }

    /// Feeds `raws` while the kernel says that `down` is down.
    fn feed(sync: &mut Sync, raws: &[Raw], down: Option<&[u16]>) -> Vec<Raw> {
        let mut out = Vec::new();
        for &raw in raws {
            sync.take(7, raw, || down.map(<[u16]>::to_vec), &mut out);
        }
        assert!(out.iter().all(|(at, _)| *at == 7));
        out.into_iter().map(|(_, raw)| raw).collect()
    }

    use Raw::{Dropped, Report};

    #[test]
    fn whole_events_are_passed_on_when_their_report_comes() {
        let mut sync = Sync::default();
        assert_eq!(feed(&mut sync, &[key(A, 1)], None), []);
        let motion = Raw::Motion { axis: 8, by: -1 };
        let out = feed(&mut sync, &[motion, Report, key(A, 2), Report], None);
        assert_eq!(out, [key(A, 1), motion, key(A, 2)]);
    }

    #[test]
    fn a_release_or_press_that_was_lost_is_said_later() {
        let mut sync = Sync::default();
        feed(&mut sync, &[key(A, 1), Report], None);
        let out = feed(&mut sync, &[Dropped, key(9, 1), Report], Some(&[B]));
        assert_eq!(out, [key(A, 0), key(B, 1)]);
        // Events that were queued after the loss say the same again.
        let out = feed(&mut sync, &[key(B, 1), Report, key(B, 0), Report], None);
        assert_eq!(out, [key(B, 0)]);
        assert!(!sync.any_down());
    }

    #[test]
    fn if_the_kernel_does_not_know_all_keys_are_released() {
        let mut sync = Sync::default();
        feed(&mut sync, &[key(A, 1), key(B, 1), Report], None);
        let out = feed(&mut sync, &[Dropped, Report], None);
        assert_eq!(out, [key(A, 0), key(B, 0)]);
    }

    #[test]
    fn a_loss_in_the_middle_of_a_packet_or_a_read() {
        let mut sync = Sync::default();
        feed(&mut sync, &[key(A, 1), Report], None);
        assert_eq!(feed(&mut sync, &[key(B, 1), Dropped], None), []);
        assert_eq!(feed(&mut sync, &[Report], Some(&[])), [key(A, 0)]);
    }

    #[test]
    fn a_release_or_repeat_without_a_press_is_nothing() {
        let mut sync = Sync::default();
        let raws = [key(A, 0), key(B, 2), Report];
        assert_eq!(feed(&mut sync, &raws, None), []);
    }

    #[test]
    fn a_loss_without_a_mark_is_found_when_idle() {
        let mut sync = Sync::default();
        feed(&mut sync, &[key(A, 1), Report], None);
        let mut out = Vec::new();
        sync.compare_when_idle(1, &[A], &mut out);
        assert_eq!(out, []);
        sync.compare_when_idle(2, &[B], &mut out);
        assert_eq!(out, [(2, key(A, 0)), (2, key(B, 1))]);
        out.clear();
        feed(&mut sync, &[key(A, 1)], None);
        sync.compare_when_idle(3, &[], &mut out);
        assert_eq!(out, [], "not in the middle of a packet");
    }
}
