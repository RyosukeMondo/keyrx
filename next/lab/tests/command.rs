//! A saved recording works as a regression test, also when it is masked.
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;
use std::process::{Command, Output};

const CONFIG: &str = "version = 1\n[[keyboard]]\nmatch = \"*\"\n[keyboard.keys]\n\
    Space = { tap = \"Space\", hold_layer = \"nav\" }\n\
    [[keyboard.when]]\nlayer = \"nav\"\n[keyboard.when.keys]\nH = \"Left\"\n";
const RECORDING: &str = "{\"keyrx_recording\":1,\"masked\":false,\"keyboards\":[[\"k\"]]}\n\
    [0,0,\"Space\",1]\n[90000,0,\"H\",1]\n[162000,0,\"Space\",0]\n[200000,0,\"H\",0]\n";

fn file(name: &str, text: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, text).unwrap();
    path
}

fn lab(arguments: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_keyrx-lab"));
    command.args(arguments).output().unwrap()
}

#[test]
fn a_masked_recording_still_notices_a_changed_limit() {
    let config = file("a.toml", CONFIG);
    let same = file("b.toml", &format!("# a comment\n{CONFIG}"));
    let quicker = CONFIG.replace("\"nav\" }", "\"nav\", after = 120 }");
    let quicker = file("c.toml", &quicker);
    let config = config.to_str().unwrap();
    let whole = file("whole.jsonl", RECORDING);
    let masked = lab(&["mask", whole.to_str().unwrap(), "--config", config]);
    let masked = String::from_utf8(masked.stdout).unwrap();
    assert!(!masked.contains("\"H\""), "{masked}");
    let masked = file("masked.jsonl", &masked);

    for (recording, changed) in [(&whole, "2 of 2"), (&masked, "1 of 2")] {
        let recording = recording.to_str().unwrap();
        let diff = |new: &PathBuf| {
            let new = new.to_str().unwrap();
            lab(&["diff", recording, "--config", config, "--new", new])
        };
        assert_eq!(diff(&same).status.code(), Some(0));
        let found = diff(&quicker);
        assert_eq!(found.status.code(), Some(1));
        let text = String::from_utf8(found.stdout).unwrap();
        assert!(text.contains(changed), "{text}");
    }
}
