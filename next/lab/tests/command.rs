//! A saved recording works as a regression test, also when it is masked.
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;
use std::process::{Command, Output};

const CONFIG: &str = "version = 1\n[[keyboard]]\nmatch = \"*\"\n[keyboard.keys]\n\
    Space = { tap = \"Space\", hold_layer = \"nav\" }\n\
    [[keyboard.when]]\nlayer = \"nav\"\n[keyboard.when.keys]\nH = \"Left\"\n";
const RECORDING: &str = "{\"keyrx_recording\":2,\"masked\":false,\"keyboards\":[[\"k\"]]}\n\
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

#[test]
fn a_changed_order_of_releases_is_a_difference() {
    let with =
        |keys: &str| CONFIG.replace("Space = { tap = \"Space\", hold_layer = \"nav\" }", keys);
    let nav = "Tab = { layer = \"nav\" }\nA = ";
    let one = file("order-a.toml", &with(&format!("{nav}\"LCtrl+B\"")));
    let other = file(
        "order-b.toml",
        &with(&format!("{nav}{{ type = [\"LCtrl\", \"B\"] }}")),
    );
    let typed = "{\"keyrx_recording\":2,\"masked\":false,\"keyboards\":[[\"k\"]]}\n\
        [0,0,\"A\",1]\n[90000,0,\"A\",0]\n";
    let typed = file("order.jsonl", typed);
    let [typed, one, other] = [&typed, &one, &other].map(|p| p.to_str().unwrap());
    let found = lab(&["diff", typed, "--config", one, "--new", other]);
    let text = String::from_utf8(found.stdout).unwrap();
    assert_eq!(found.status.code(), Some(1), "{text}");
    assert!(text.contains("after   LCtrl up"), "{text}");
}

#[test]
fn a_layer_without_rules_is_mentioned() {
    let text = CONFIG.replace("\nlayer = \"nav\"", "\nlayer = [\"!game\"]");
    let config = file("notes.toml", &text);
    let found = lab(&["check", config.to_str().unwrap()]);
    let text = String::from_utf8(found.stdout).unwrap();
    assert!(
        text.contains("line 5: no rule is for layer \"nav\""),
        "{text}"
    );
    assert!(
        text.contains("line 9: no key switches on layer \"game\""),
        "{text}"
    );
    assert_eq!(found.status.code(), Some(0));
}

#[test]
fn a_hold_that_starts_later_is_a_difference_and_a_missing_file_an_error() {
    let with = |after: &str| {
        let hold = format!("Space = {{ hold = \"LCtrl\", after = {after} }}");
        CONFIG.replace(
            "Space = { tap = \"Space\", hold_layer = \"nav\" }",
            &format!("Tab = {{ layer = \"nav\" }}\n{hold}"),
        )
    };
    let (one, other) = (
        file("time-a.toml", &with("100")),
        file("time-b.toml", &with("550")),
    );
    let typed = "{\"keyrx_recording\":2,\"masked\":false,\"keyboards\":[[\"k\"]]}\n\
        [0,0,\"Space\",1]\n[600000,0,\"Space\",0]\n";
    let typed = file("time.jsonl", typed);
    let [typed, one, other] = [&typed, &one, &other].map(|p| p.to_str().unwrap());
    let found = lab(&["diff", typed, "--config", one, "--new", other]);
    let text = String::from_utf8(found.stdout).unwrap();
    assert!(text.contains("up to 450 ms"), "{text}");
    assert_eq!(found.status.code(), Some(1));
    let missing = lab(&["diff", "no-such-file", "--config", one, "--new", other]);
    assert_eq!(missing.status.code(), Some(2));
}
