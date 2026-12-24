//! Reading files, and what a mistake in one says.
#![allow(clippy::unwrap_used)]

use keyrx_config::{parse, write};

const GOOD: &str = r#"version = 1

[[keyboard]]
match = "*"

[keyboard.keys]
CapsLock = "Escape"
Space = { tap = "Space", hold_layer = "nav" }
A = { tap = "A", hold = "LCtrl", after = 180, typing = "ignored" }
F1 = "LCtrl+LShift+T"
F2 = { type = ["H", "I"] }
F3 = { toggle = "game" }
RShift = { once = "RShift", within = 900 }

[[keyboard.when]]
layer = ["nav", "!game"]
[keyboard.when.keys]
H = "Left"

[[keyboard.when]]
ime = true
language = "ja"
device = "*numpad*"
[keyboard.when.keys]
J = "Down"
"#;

#[test]
fn what_is_written_reads_back_the_same() {
    let keymap = parse(GOOD).unwrap();
    assert_eq!(write(&keymap).unwrap(), GOOD);
}

fn problems(text: &str) -> Vec<String> {
    let problems = parse(text).unwrap_err();
    problems.iter().map(ToString::to_string).collect()
}

#[test]
fn every_mistake_is_reported_with_its_line_and_a_hint() {
    let text = GOOD
        .replace("\"Escape\"", "\"Esacpe\"")
        .replace("hold_layer = \"nav\"", "hold_layer = \"nva\"")
        .replace("ime = true", "imee = true")
        .replace("after = 180", "after = -1");
    assert_eq!(
        problems(&text),
        [
            "line 7: there is no key \"Esacpe\"; did you mean \"Escape\"?",
            "line 9: \"after\" takes milliseconds, 0 to 65535",
            "line 16: no key switches on layer \"nav\"; did you mean \"nva\"?",
            "line 21: unknown setting \"imee\"; did you mean \"ime\"?",
        ]
    );
}

#[test]
fn other_mistakes() {
    for (text, says) in [
        ("", "line 1: the file must say version = 1"),
        ("version = 1", "there is no [[keyboard]]"),
        (
            "version = 1\n[[keyboard]]\nkeys = 3",
            "line 3: \"keys\" is a table",
        ),
        (
            "version = 1\n[[keyboard]]\n[keyboard.keys]\nA = 3",
            "line 4: expected a key",
        ),
        (
            "version = 1\n[[keyboard]]\n[keyboard.keys]\nA = \"B\"\nA = \"C\"",
            "line 5: duplicate key",
        ),
        (
            "version = 1\n[[keyboard]]\n[keyboard.keys]\nA = { hold = \"B\", layer = \"x\" }",
            "line 4: expected a key",
        ),
        (
            "version = 1\n[[keyboard]]\n[keyboard.keys]\nA = { once = \"B\", after = 3 }",
            "line 4: \"after\" does not go with \"once\"; these do: within",
        ),
    ] {
        let first = problems(text).remove(0);
        assert!(first.starts_with(says), "{first} / {says}");
    }
}

#[test]
fn one_mistake_is_one_problem_and_shows_the_way() {
    let with = |setting: &str| {
        let line = format!("hold_layer = \"nav\", {setting} = 90");
        problems(&GOOD.replace("hold_layer = \"nav\"", &line))
    };
    let start = "does not go with \"hold_layer\";";
    assert_eq!(
        with("afterr"),
        [format!(
            "line 8: \"afterr\" {start} did you mean \"after\"?"
        )]
    );
    assert_eq!(
        with("timeout"),
        [format!(
            "line 8: \"timeout\" {start} these do: tap, after, typing"
        )]
    );
}
