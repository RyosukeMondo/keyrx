//! The connection, against a small service that follows
//! `next/host/src/protocol.rs`.
#![allow(clippy::unwrap_used)]

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

use keyrx_app_core::{Ask, Folders, Shell};
use serde_json::{json, Value};
use tempfile::TempDir;

struct Setup {
    dir: TempDir,
    shell: Shell,
    ended: Receiver<Value>,
}

/// `answer` gets each request and the way back; false closes the connection.
fn setup(answer: impl Fn(Value, &mut UnixStream) -> bool + Send + 'static) -> Setup {
    let dir = TempDir::new().unwrap();
    let at = |name: &str| dir.path().join(name);
    let folders = Folders {
        sockets: vec![at("socket")],
        profiles: at("p"),
        state: at("s"),
    };
    fs::create_dir(&folders.profiles).unwrap();
    fs::write(at("p/work.toml"), "old").unwrap();
    let listener = UnixListener::bind(&folders.sockets[0]).unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            for line in BufReader::new(stream.try_clone().unwrap()).lines() {
                let Ok(line) = line else { break };
                if !answer(serde_json::from_str(&line).unwrap(), &mut stream) {
                    let _ = stream.shutdown(std::net::Shutdown::Both);
                    break;
                }
            }
        }
    });
    let (tell, ended) = channel();
    let shell = Shell::new(&folders, move |heard| drop(tell.send(heard)));
    Setup { dir, shell, ended }
}

fn say(stream: &mut UnixStream, id: &Value, body: Value) {
    let mut line = body;
    line["v"] = json!(1);
    line["id"] = id.clone();
    writeln!(stream, "{line}").unwrap();
}

/// Everything is `done`, and a trial ends at the next request.
fn plain(request: Value, stream: &mut UnixStream) -> bool {
    match request["ask"].as_str().unwrap() {
        "use" => say(
            stream,
            &request["id"],
            json!({"ok": {"is": "trial", "seconds": 15.0}}),
        ),
        "keep" => {
            let used = json!(request["id"].as_u64().unwrap() - 1);
            say(
                stream,
                &used,
                json!({"ok": {"is": "trial_ended", "kept": true, "because": "kept"}}),
            );
            say(stream, &request["id"], json!({"ok": {"is": "done"}}));
        }
        "pause" => return false,
        _ => say(
            stream,
            &request["id"],
            json!({"error": {"kind": "busy", "message": "no", "problems": []}}),
        ),
    }
    true
}

impl Setup {
    fn file(&self) -> String {
        fs::read_to_string(self.dir.path().join("p/work.toml")).unwrap()
    }
    fn end(&self) -> Value {
        self.ended.recv_timeout(Duration::from_secs(5)).unwrap()
    }
}

#[test]
fn a_kept_trial_leaves_the_new_text() {
    let s = setup(plain);
    let trial = s.shell.try_text("work".into(), "new", "old").unwrap();
    assert_eq!(trial["seconds"], 15.0);
    s.shell.link.ask(&Ask::Keep).unwrap();
    assert_eq!(s.end()["kept"], true);
    s.shell.files.give_up();
    assert_eq!(s.file(), "new");
}

#[test]
fn a_service_that_goes_away_ends_the_trial() {
    let s = setup(plain);
    s.shell.try_text("work".into(), "new", "old").unwrap();
    assert_eq!(
        s.shell.link.ask(&Ask::Pause).unwrap_err().kind,
        "no_service"
    );
    assert_eq!(s.end()["kept"], false);
    assert_eq!(s.file(), "old");
    // The next question makes a new connection.
    assert_eq!(s.shell.link.ask(&Ask::Status).unwrap_err().kind, "busy");
}

#[test]
fn a_refused_text_is_taken_back() {
    let s = setup(|request, stream| {
        let error = json!({"error": {"kind": "bad_profile", "message": "x", "problems": [{"place": null, "message": "y"}]}});
        say(stream, &request["id"], error);
        true
    });
    let refusal = s.shell.try_text("work".into(), "wrong", "old").unwrap_err();
    assert_eq!(refusal.kind, "bad_profile");
    assert_eq!(refusal.problems.len(), 1);
    assert_eq!(s.file(), "old");
}

#[test]
fn a_window_that_closes_ends_its_connection_and_with_it_all_it_wished_for() {
    let (tell, asked) = channel();
    let s = setup(move |request, stream| {
        tell.send(request["ask"].clone()).unwrap();
        say(stream, &request["id"], json!({"ok": {"is": "done"}}));
        true
    });
    s.shell.leave();
    s.shell.plain_keys(true).unwrap();
    s.shell.leave();
    assert_eq!(s.end()["is"], "gone");
    s.shell.leave();
    s.shell.link.ask(&Ask::Status).unwrap();
    let asked: Vec<_> = asked.try_iter().collect();
    assert_eq!(asked, ["plain_keys", "status"]);
}

#[test]
fn news_and_late_answers_are_passed_on_and_a_lost_connection_is_told() {
    let s = setup(|request, stream| {
        let id = &request["id"];
        let ok = |body: Value| json!({ "ok": body });
        match request["ask"].as_str().unwrap() {
            "news" => {
                for mode in ["remapping", "paused"] {
                    say(
                        stream,
                        id,
                        ok(json!({"is": "news", "status": {"mode": mode}})),
                    );
                }
            }
            "record" => {
                say(stream, id, ok(json!({"is": "confirm_on_keyboard"})));
                say(
                    stream,
                    id,
                    ok(json!({"is": "record_refused", "because": "time"})),
                );
            }
            _ => return false,
        }
        true
    });
    let first = s.shell.ask(&Ask::News).unwrap();
    assert_eq!(first["status"]["mode"], "remapping");
    assert_eq!(s.end()["status"]["mode"], "paused");
    let asked = s
        .shell
        .ask(&Ask::Record {
            on: true,
            japanese: false,
        })
        .unwrap();
    assert_eq!(asked["is"], "confirm_on_keyboard");
    assert_eq!(s.end()["because"], "time");
    s.shell.ask(&Ask::Rules).unwrap_err();
    assert_eq!(s.end()["is"], "gone");
}

#[test]
fn a_field_that_still_listens_gets_plain_keys_from_the_next_service_too() {
    let (tell, asked) = channel();
    let s = setup(move |request, stream| {
        let ask = request["ask"].as_str().unwrap().to_owned();
        tell.send(ask.clone()).unwrap();
        say(stream, &request["id"], json!({"ok": {"is": "done"}}));
        ask != "resume"
    });
    s.shell.plain_keys(true).unwrap();
    s.shell.plain_keys(true).unwrap();
    s.shell.ask(&Ask::Resume).unwrap();
    assert_eq!(s.end()["is"], "gone");
    s.shell.plain_keys(true).unwrap();
    let asked: Vec<_> = asked.try_iter().collect();
    assert_eq!(asked, ["plain_keys", "resume", "plain_keys"]);
}

#[test]
fn without_a_service_nothing_is_written() {
    let dir = TempDir::new().unwrap();
    let at = |name: &str| dir.path().join(name);
    fs::create_dir(at("p")).unwrap();
    fs::write(at("p/work.toml"), "old").unwrap();
    let folders = Folders {
        sockets: vec![at("absent"), at("none")],
        profiles: at("p"),
        state: at("s"),
    };
    let shell = Shell::new(&folders, |_| ());
    assert_eq!(
        shell
            .try_text("work".into(), "new", "old")
            .unwrap_err()
            .kind,
        "no_service"
    );
    assert_eq!(fs::read_to_string(at("p/work.toml")).unwrap(), "old");
}

#[test]
fn the_window_cannot_ask_for_more_than_it_needs() {
    let read = |v: Value| serde_json::from_value::<Ask>(v);
    assert!(read(json!({"ask": "use", "profile": "work"})).is_ok());
    assert!(read(json!({"ask": "stop"})).is_err());
    assert!(read(json!({"ask": "lock"})).is_err());
    assert!(read(json!({"ask": "use", "profile": "work", "v": 2})).is_err());
}
