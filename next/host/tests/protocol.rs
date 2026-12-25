//! How the messages look on the socket.
#![allow(clippy::unwrap_used)]

use keyrx_host::protocol::{Answer, Ask, Body, Fault, FaultKind, Reply, Request};

#[test]
fn requests_are_flat_lines() {
    let line = r#"{"v":1,"id":7,"ask":"use","profile":"work"}"#;
    let request: Request = serde_json::from_str(line).unwrap();
    let profile = "work".to_owned();
    assert_eq!(request.ask, Ask::Use { profile });
    assert_eq!(serde_json::to_string(&request).unwrap(), line);
    let short = r#"{"v":1,"ask":"why"}"#;
    let request: Request = serde_json::from_str(short).unwrap();
    let (all_keys, japanese) = (false, false);
    assert_eq!(request.ask, Ask::Why { all_keys, japanese });
}

#[test]
fn replies_say_ok_or_error() {
    let reply = |body| Reply { v: 1, id: 2, body };
    let done = serde_json::to_string(&reply(Body::Ok(Answer::Done))).unwrap();
    assert_eq!(done, r#"{"v":1,"id":2,"ok":{"is":"done"}}"#);
    let fault = Fault::new(FaultKind::NoTrial, "x");
    let text = serde_json::to_string(&reply(Body::Error(fault.clone()))).unwrap();
    assert_eq!(
        text,
        r#"{"v":1,"id":2,"error":{"kind":"no_trial","message":"x"}}"#
    );
    let back: Reply = serde_json::from_str(&text).unwrap();
    assert_eq!(back.body, Body::Error(fault));
}
