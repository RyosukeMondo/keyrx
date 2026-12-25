//! The thread that watches the loop: what it tells last stays, and a stop that
//! takes long is no hang.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;
use std::time::Duration;

use keyrx_engine::Micros;
use keyrx_host::beat::{Beat, Sign};
use keyrx_host::last_look::{watch, LastLook, Unread};
use keyrx_host::platform::{Listener, Platform, Stop, Stream};
use keyrx_host::trial::Block;

const FREEZE: Duration = Duration::from_millis(200);

#[derive(Clone, PartialEq, Eq, Debug)]
enum Seen {
    Heard(Option<Block>),
    Looked,
    Ended,
}

/// Tells what the watchdog would hear.
#[derive(Clone)]
struct Line(Sender<Seen>);

impl Beat for Line {
    fn beat(&mut self, _: Micros, sign: Sign) -> bool {
        self.0.send(Seen::Heard(sign.block)).is_ok()
    }

    /// Another time after each sign, as if none came too early.
    fn next(&self) -> Micros {
        static ROUND: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        ROUND.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    }
}

/// Finds that something is missing.
impl LastLook for Line {
    fn unread(&mut self) -> Unread {
        let _ = self.0.send(Seen::Looked);
        Unread {
            lost: true,
            ..Unread::default()
        }
    }
}

struct Pretend(Line);

impl Platform for Pretend {
    fn beat(&self, _: Duration) -> std::io::Result<Box<dyn Beat>> {
        Ok(Box::new(self.0.clone()))
    }
    /// The end takes a while, and the loop can wake up in it.
    fn end_at_once(&self) -> ! {
        std::thread::sleep(FREEZE);
        let _ = self.0 .0.send(Seen::Ended);
        loop {
            std::thread::park();
        }
    }
    fn usual_socket(&self) -> Option<PathBuf> {
        panic!("not asked")
    }
    fn listen(&self, _: &Path) -> Result<Box<dyn Listener>, String> {
        panic!("not asked")
    }
    fn connect(&self, _: &Path) -> std::io::Result<Arc<dyn Stream>> {
        panic!("not asked")
    }
    fn when_asked_to_stop(&self, _: Stop) -> std::io::Result<()> {
        panic!("not asked")
    }
    fn starting(&self, _: &mut Command) {}
    fn ask_to_stop(&self, _: &Child) {}
    fn watching(&self) {}
    fn cleared(&self) {}
    fn at_sign_in(&self, _: Option<bool>) -> Result<bool, String> {
        panic!("not asked")
    }
}

/// The sign of life of a loop that is watched.
fn watched(tell: Sender<Seen>) -> Box<dyn Beat> {
    let line = Line(tell);
    let platform = Box::leak(Box::new(Pretend(line.clone())));
    let (look, beat) = (Box::new(line.clone()), Box::new(line));
    watch(look, beat, FREEZE, platform).unwrap()
}

#[test]
fn what_the_last_look_tells_is_not_taken_back() {
    let (tell, seen) = channel();
    let (wake, woken) = channel();
    // The loop. In the end it waits for ever, as it should.
    std::thread::spawn(move || {
        let mut beat = watched(tell);
        beat.beat(0, Sign::default());
        woken.recv().unwrap();
        beat.beat(1, Sign::default());
    });
    let next = || seen.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(next(), Seen::Heard(None));
    assert_eq!(next(), Seen::Looked);
    assert_eq!(next(), Seen::Heard(Some(Block::KeysLost)));
    // It wakes up between that and the end.
    wake.send(()).unwrap();
    assert_eq!(next(), Seen::Ended);
}

#[test]
fn a_stop_that_takes_long_is_no_hang() {
    let (tell, seen) = channel();
    let mut beat = watched(tell);
    let sign = Sign::default();
    beat.beat(0, sign);
    let stopping = true;
    beat.beat(1, Sign { stopping, ..sign });
    std::thread::sleep(FREEZE * 4);
    let seen: Vec<_> = seen.try_iter().collect();
    assert_eq!(seen, [Seen::Heard(None), Seen::Heard(None)]);
}
