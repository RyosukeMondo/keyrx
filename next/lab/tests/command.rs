//! A saved recording works as a regression test, also when it is masked.
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;
use std::path::MAIN_SEPARATOR;
use std::process::{Command, Output};

const CONFIG: &str = "version = 1\n[[keyboard]]\nmatch = \"*\"\n[keyboard.keys]\n\
    Space = { tap = \"Space\", hold_layer = \"nav\" }\n\
    [[keyboard.when]]\nlayer = \"nav\"\n[keyboard.when.keys]\nH = \"Left\"\n";
const RECORDING: &str = "{\"keyrx_recording\":3,\"masked\":false,\"keyboards\":[[\"k\"]]}\n\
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
    let typed = "{\"keyrx_recording\":3,\"masked\":false,\"keyboards\":[[\"k\"]]}\n\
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
        text.contains("notes.toml:5: no rule is for layer \"nav\""),
        "{text}"
    );
    assert!(
        text.contains("notes.toml:9: no key switches on layer \"game\""),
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
    let typed = "{\"keyrx_recording\":3,\"masked\":false,\"keyboards\":[[\"k\"]]}\n\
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

const SCRIPT: &str = "device_start(\"*\");\ntap_hold(\"Space\", \"VK_Space\", \"MD_00\", 200);\n\
    when_start(\"MD_00\");\nload(\"moves.rhai\");\nwhen_end();\nmap(\"J\", \"MD_01\");\ndevice_end();\n";

#[test]
fn a_script_is_explained_with_file_and_line() {
    file("moves.rhai", "// Left\n\nmap(\"H\", \"VK_Left\");\n");
    let script = file("script.rhai", SCRIPT);
    let later = RECORDING
        .replace("162000", "262000")
        .replace("200000", "300000");
    let recording = file("script.jsonl", &later.replace("90000", "250000"));
    let [script, recording] = [&script, &recording].map(|p| p.to_str().unwrap());
    let folder = env!("CARGO_TARGET_TMPDIR");
    for (language, wanted) in [
        ("--steps", "Did what the rule says"),
        ("--ja", "規則どおり"),
    ] {
        let found = lab(&["explain", recording, "--config", script, language]);
        let text = String::from_utf8(found.stdout).unwrap();
        let place = format!("[{folder}{MAIN_SEPARATOR}moves.rhai:3]");
        let line = text.lines().find(|l| l.contains(wanted)).unwrap();
        assert!(line.contains(&place), "{text}");
        assert!(!text.contains("[line ") && !text.contains("行目"), "{text}");
    }
    let json = lab(&["explain", recording, "--config", script, "--json"]);
    let cards: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    assert_eq!(cards.pointer("/1/line").unwrap(), 3);

    let checked = lab(&["check", script]);
    let text = String::from_utf8(checked.stdout).unwrap();
    let note =
        format!("note: {folder}{MAIN_SEPARATOR}script.rhai:6: no rule is for layer \"md_01\"");
    assert!(
        text.starts_with("3 rules, 2 layers\n") && text.contains(&note),
        "{text}"
    );

    // The same rules as settings: no difference.
    let settings = CONFIG.replace("\"nav\"", "\"md_00\"").replace(
        "[[keyboard.when]]",
        "J = { layer = \"md_01\" }\n[[keyboard.when]]",
    );
    let settings = file("script-as.toml", &settings);
    let same = lab(&[
        "diff",
        recording,
        "--config",
        script,
        "--new",
        settings.to_str().unwrap(),
    ]);
    assert_eq!(same.status.code(), Some(0));

    let wrong = file("wrong.rhai", "\nmap(\"H\", \"VK_Left\");\n");
    let wrong = lab(&["check", wrong.to_str().unwrap()]);
    let text = String::from_utf8(wrong.stderr).unwrap();
    assert!(
        text.contains("wrong.rhai:2: map() must stand between"),
        "{text}"
    );
}

#[test]
fn a_script_runs_in_a_process_apart() {
    let good = file(
        "good.rhai",
        "device_start(\"*\"); map(\"A\", \"VK_B\"); device_end();",
    );
    let answer = lab(&["read-profile", good.to_str().unwrap()]);
    let answer: serde_json::Value = serde_json::from_slice(&answer.stdout).unwrap();
    assert_eq!(answer.get("script"), Some(&true.into()));
    let greedy = "let s = \"a\"; for i in 0..15 { s += s; }\ns.replace(\"a\", s);";
    let greedy = file("greedy.rhai", greedy);
    let checked = lab(&["check", greedy.to_str().unwrap()]);
    assert_eq!(checked.status.code(), Some(2));
    let said = String::from_utf8(checked.stderr).unwrap();
    assert!(said.contains("greedy.rhai:2: a text grows"), "{said}");
}
