//! How much later a key arrives because of keyrx.
//!
//! Two pretend keyboards get key events in turn: one that the service holds
//! and one that it does not. A thread for each waits in a blocking read, on
//! the output of the service and on the other keyboard itself. The time from
//! just before the write to just after the read is measured for both, so what
//! uinput, the scheduler and the test cost is in both, and the difference is
//! what keyrx adds.
//!
//!   SHOW=1 scripts/uinput-tests.sh --release latency
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

mod pretend;

use std::path::Path;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

use evdev::raw_stream::RawDevice;
use evdev::InputEventKind;
use keyrx_engine::{Engine, Key, Silent};
use keyrx_migrate::random::Random;
use keyrx_migrate::{convert, load};
use pretend::service::Service;
use pretend::{node, Pretend};

const EVENTS: usize = 10_000;

/// Reads the device called `name` until it is gone, and says when each key
/// event was there.
fn arrivals(name: &str) -> Receiver<Instant> {
    let mut device = RawDevice::open(node(name).unwrap()).unwrap();
    device.grab().unwrap();
    let (tell, arrived) = channel();
    std::thread::spawn(move || {
        while let Ok(events) = device.fetch_events() {
            let at = Instant::now();
            let keys = events.filter(|e| matches!(e.kind(), InputEventKind::Key(_)));
            keys.for_each(|_| tell.send(at).unwrap_or_default());
        }
    });
    arrived
}

/// Keys that send one key at once, so that no rule makes anybody wait.
fn quick_keys(text: &str) -> Vec<Key> {
    let keymap = Arc::new(keyrx_config::parse(text).unwrap());
    let is_quick = |&key: &Key| {
        let mut engine = Engine::new(Arc::clone(&keymap));
        let keyboard = engine.attach(vec!["any".into()]);
        [(true, 1_000), (false, 2_000)]
            .into_iter()
            .all(|(press, at)| {
                let mut sent = Vec::new();
                engine.key(at, keyboard, key, press, &mut sent, &mut Silent);
                sent.len() == 1
            })
    };
    let letters = ('A'..='Z').map(|c| pretend::key(&c.to_string()));
    letters.filter(is_quick).collect()
}

fn once(keyboard: &mut Pretend, key: Key, press: bool, arrived: &Receiver<Instant>) -> Duration {
    let written = Instant::now();
    keyboard.key(key.name().unwrap(), press);
    let at = arrived.recv_timeout(pretend::LIMIT).expect("a key");
    at.duration_since(written)
}

/// p50, p99, p99.9 and the longest, in microseconds.
fn summary(what: &str, times: &mut [Duration]) -> [f64; 4] {
    times.sort_unstable();
    let at = |per_mille: usize| times[(times.len() - 1) * per_mille / 1000];
    let all = [500, 990, 999, 1000].map(|p| at(p).as_secs_f64() * 1e6);
    let [p50, p99, p999, max] = all;
    println!("{what:<28} p50 {p50:7.1}  p99 {p99:7.1}  p99.9 {p999:7.1}  max {max:7.1} us");
    all
}

fn measure(recording: bool) -> f64 {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/user_layout.rhai");
    let text = keyrx_config::write(&convert(&load(&example).unwrap()).keymap).unwrap();
    let keys = quick_keys(&text);
    assert!(keys.len() > 5);
    let mut other = Pretend::new("other");
    let mut held = Pretend::new("held");
    let service = Service::start(&held, &text);
    if recording {
        service.ok(&["record", "on"]);
    }
    let direct = arrivals(&other.name);
    let through = arrivals(&service.output_name());
    let mut random = Random(9);
    let (mut without, mut with) = (Vec::new(), Vec::new());
    for _ in 0..EVENTS / 2 {
        let key = random.pick(&keys).unwrap();
        for press in [true, false] {
            // People type slowly enough for the processor to fall asleep.
            std::thread::sleep(Duration::from_micros(1_000 + random.below(5_000)));
            without.push(once(&mut other, key, press, &direct));
            std::thread::sleep(Duration::from_micros(1_000 + random.below(5_000)));
            with.push(once(&mut held, key, press, &through));
        }
    }
    let load = std::fs::read_to_string("/proc/loadavg").unwrap();
    println!(
        "{EVENTS} events each, recording: {recording}, load {}",
        load.trim()
    );
    let without = summary("without keyrx", &mut without);
    let with = summary("with keyrx", &mut with);
    println!(
        "keyrx adds                   p50 {:7.1}  p99 {:7.1} us",
        with[0] - without[0],
        with[1] - without[1]
    );
    with[1] - without[1]
}

#[test]
#[ignore = "measures: scripts/uinput-tests.sh --release latency"]
fn keyrx_adds_less_than_a_millisecond() {
    for recording in [false, true] {
        let added = measure(recording);
        assert!(added < 1_000.0, "{added} us");
    }
}
