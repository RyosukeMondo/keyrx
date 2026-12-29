//! The pipe, on Windows or in Wine: who gets in, and what a closed one does.
#![cfg(windows)]
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use keyrx_host::platform::{Listener, Stream};
use keyrx_os_windows::windows::pipe::{connect, usual_name, Door};

fn name(what: &str) -> PathBuf {
    format!(r"\\.\pipe\keyrx-test-{}-{what}", std::process::id()).into()
}

fn pair(what: &str) -> (Arc<dyn Stream>, Arc<dyn Stream>) {
    let door = Door::open(&name(what), false).unwrap();
    let server = std::thread::spawn(move || door.accept().unwrap().unwrap());
    let client = connect(&name(what)).unwrap();
    (server.join().unwrap(), Arc::new(client))
}

#[test]
fn both_sides_talk_at_the_same_time() {
    let (server, client) = pair("talk");
    let reader = Arc::clone(&client);
    let waits = std::thread::spawn(move || {
        let mut got = [0; 8];
        let read = reader.read(&mut got).unwrap();
        got[..read].to_vec()
    });
    std::thread::sleep(Duration::from_millis(100));
    // While this side waits for an answer it can still ask.
    assert_eq!(client.write(b"ask").unwrap(), 3);
    let mut got = [0; 8];
    assert_eq!(server.read(&mut got).unwrap(), 3);
    server.write(b"answer").unwrap();
    assert_eq!(waits.join().unwrap(), b"answer");
}

#[test]
fn what_was_written_before_the_end_still_arrives() {
    let (server, client) = pair("end");
    server.write(b"last").unwrap();
    server.close();
    drop(server);
    let mut got = [0; 8];
    assert_eq!(client.read(&mut got).unwrap(), 4);
    assert_eq!(client.read(&mut got).unwrap(), 0);
    let error = client.write(b"x").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::BrokenPipe);
}

#[test]
fn closing_wakes_whoever_waits_and_limits_hold() {
    let (server, client) = pair("close");
    server
        .read_within(Some(Duration::from_millis(200)))
        .unwrap();
    let start = Instant::now();
    let error = server.read(&mut [0; 8]).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::TimedOut);
    assert!(start.elapsed() >= Duration::from_millis(190));
    server.read_within(None).unwrap();
    let reader = Arc::clone(&server);
    let waits = std::thread::spawn(move || reader.read(&mut [0; 8]).unwrap());
    std::thread::sleep(Duration::from_millis(100));
    server.close();
    assert_eq!(waits.join().unwrap(), 0);
    drop(client);
}

#[test]
fn a_side_that_does_not_read_stops_nobody_for_ever() {
    let (server, client) = pair("full");
    server.write_within(Duration::from_millis(200)).unwrap();
    let block = [0; 64 * 1024];
    let mut written = 0;
    let error = loop {
        match server.write(&block) {
            Ok(bytes) => written += bytes,
            Err(error) => break error,
        }
        assert!(written < 100 * block.len(), "it never fills up");
    };
    assert_eq!(error.kind(), ErrorKind::TimedOut);
    drop(client);
}

#[test]
fn the_name_is_taken_once() {
    let _first = Door::open(&name("once"), false).unwrap();
    let second = Door::open(&name("once"), false).map(|_| ()).unwrap_err();
    assert!(second.contains("another service"), "{second}");
    assert!(connect(&name("nobody")).is_err());
    assert!(usual_name().unwrap().to_str().unwrap().contains("S-1-"));
}
