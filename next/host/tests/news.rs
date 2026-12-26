//! News over the socket: nobody shows an old state for the present one.
#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

#[path = "common/running.rs"]
mod running;

use std::time::Duration;

use keyrx_host::client::Client;
use keyrx_host::protocol::{Answer, Ask, Body, Mode, Status};
use running::{rules, Running};

/// `None`: the connection is closed.
fn next(client: &mut Client, within: u64) -> std::io::Result<Option<Status>> {
    match client.hear(Some(Duration::from_millis(within))) {
        Ok(reply) => match reply.body {
            Body::Ok(Answer::News { status }) => Ok(Some(status)),
            other => panic!("{other:?}"),
        },
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => Ok(None),
        Err(e) => Err(e),
    }
}

/// A listener that is too slow does not get the later news with a hole before
/// them: it gets all in a row, then the end, and asks again.
#[test]
fn news_never_go_on_behind_a_hole() {
    let mut r = Running::new();
    r.profile("ab.toml", &rules("A = \"B\""));
    r.keep("ab");
    let mut slow = r.other_client();
    slow.say(Ask::News).unwrap();
    let mut mode = next(&mut slow, 2_000).unwrap().unwrap().mode;
    assert_eq!(mode, Mode::Remapping);
    // It reads nothing while much happens.
    for _ in 0..1_500 {
        r.ok(Ask::Pause);
        r.ok(Ask::Resume);
    }
    r.ok(Ask::Pause);
    let mut heard = 0;
    while let Some(status) = next(&mut slow, 2_000).expect("news, or the end") {
        assert_ne!(status.mode, mode, "one is missing after {heard}");
        mode = status.mode;
        heard += 1;
    }
    assert!(
        (1..3_001).contains(&heard),
        "{heard}: it was never too slow"
    );
    let mut again = r.other_client();
    again.say(Ask::News).unwrap();
    let now = next(&mut again, 2_000).unwrap().unwrap();
    assert_eq!(now.mode, Mode::Paused);
}

/// Nobody is told of a change that did not happen.
#[test]
fn a_profile_that_cannot_be_used_is_no_news() {
    let mut r = Running::new();
    r.profile("ab.toml", &rules("A = \"B\""));
    r.profile("bad.toml", &rules("A = 7"));
    r.keep("ab");
    let mut others = r.other_client();
    others.say(Ask::News).unwrap();
    let before = next(&mut others, 2_000).unwrap().unwrap();
    assert_eq!(before.profile.as_deref(), Some("ab"));
    r.fault(Ask::Use {
        profile: "bad".into(),
    });
    assert!(next(&mut others, 300).is_err(), "it hears nothing");
}
