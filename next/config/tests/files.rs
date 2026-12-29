//! Reading files, and what a mistake in one says.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use keyrx_config::{parse, write};

const GOOD: &str = r#"version = 1

[[keyboard]]
match = "*"
chord_within = 60

[keyboard.hands]
left = ["Num6"]
right = ["B"]

[keyboard.keys]
CapsLock = "Escape"
Space = { tap = "Space", hold_layer = "nav" }
A = { tap = "A", hold = "LCtrl", after = 180, typing = "ignored" }
S = { tap = "S", hold = "LAlt", typing = "other_hand", pause = 150 }
F1 = "LCtrl+LShift+T"
F2 = { type = ["H", "I"] }
F3 = { toggle = "game" }
RShift = { once = "RShift", within = 900, after = 300 }
RCtrl = { once = "RCtrl" }
"J+K" = "Escape"
"J+K+L" = { layer = "nav" }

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

[[keyboard.when]]
app = ["firefox*", "Chromium", "!*private*"]
[keyboard.when.keys]
J = "PageDown"
"#;

#[test]
fn what_is_written_reads_back_the_same() {
    let keymap = parse(GOOD).unwrap();
    assert_eq!(write(&keymap).unwrap(), GOOD);
}

const EXACT: &str = r#"version = 1

[[keyboard]]
match = "*"
exact_modifiers = true

[keyboard.keys]
B = { tap = "LCtrl+F2", hold_layer = "one", after = "never", typing = "at_once" }
S = "!Shift+Quote"

[[keyboard.when]]
layer = "one"
held = ["Ctrl", "!Shift", "!Alt", "Meta"]
[keyboard.when.keys]
W = "Num1"
"#;

#[test]
fn a_file_with_exact_modifiers_reads_back_the_same() {
    let keymap = parse(EXACT).unwrap();
    assert!(keymap.blocks[0].exact_modifiers());
    assert_eq!(write(&keymap).unwrap(), EXACT);
    assert_eq!(keyrx_config::notes(&keymap), []);
}

fn problems(text: &str) -> Vec<String> {
    let problems = parse(text).unwrap_err();
    problems.iter().map(ToString::to_string).collect()
}

#[test]
fn every_mistake_is_reported_with_its_line_and_a_hint() {
    let text = GOOD
        .replace("CapsLock = \"Escape\"", "CapsLock = \"Esacpe\"")
        .replace("hold_layer = \"nav\"", "hold_layer = \"nva\"")
        .replace("{ layer = \"nav\" }", "\"Tab\"")
        .replace("ime = true", "imee = true")
        .replace("after = 180", "after = -1");
    assert_eq!(
        problems(&text),
        [
            "line 12: there is no key \"Esacpe\"; did you mean \"Escape\"?",
            "line 14: \"after\" takes milliseconds, 0 to 65535",
            "line 25: no key switches on layer \"nav\"; did you mean \"nva\"?",
            "line 30: unknown setting \"imee\"; did you mean \"ime\"?",
        ]
    );
}

#[test]
fn other_mistakes() {
    for (text, says) in [
        ("", "line 1: the file must say version = 1"),
        ("version = 1", "there is no [[keyboard]]"),
        (
            "# mine\nversion = 2\n[[keyboard]]",
            "line 2: the file must say",
        ),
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
            "version = 1\n[[keyboard]]\n[keyboard.keys]\nA = { once = \"B\", typing = 3 }",
            "line 4: \"typing\" does not go with \"once\"; these do: within, after",
        ),
        (
            "version = 1\n[[keyboard]]\nmatch = \"\"",
            "line 3: \"match\" takes a keyboard name",
        ),
        (
            "version = 1\n[[keyboard]]\n[[keyboard.when]]\nlayer = []\n[keyboard.when.keys]",
            "line 4: \"layer\" takes a name or a list",
        ),
        (
            "version = 1\n[[keyboard]]\n[keyboard.keys]\nA = { tap = \"A\", hold = \"LShift+B\" }",
            "line 4: \"LShift+B\" is a combination; only one key",
        ),
        (
            "version = 1\n[[keyboard]]\n[keyboard.keys]\nA = \"esc\"",
            "line 4: there is no key \"esc\"; it is called \"Escape\" here",
        ),
        (
            "version = 1\n[[keyboard]]\n[[keyboard.when]]\ndevice = [\"a\", \"b\"]\n[keyboard.when.keys]",
            "line 4: \"device\" takes one name; write one",
        ),
        (
            "version = 1\n[[keyboard]]\n[[keyboard.when]]\napp = \"!\"\n[keyboard.when.keys]",
            "line 4: \"!\" needs the name of an application",
        ),
        (
            "version = 1\n[[keyboard]]\n[[keyboard.when]]\napp = true\n[keyboard.when.keys]",
            "line 4: \"app\" takes a name or a list",
        ),
        (
            "version = 1\n[[keyboard]]\n[[keyboard.when]]\napps = \"a\"\n[keyboard.when.keys]",
            "line 4: unknown setting \"apps\"; did you mean \"app\"?",
        ),
        (
            "version = 1\n[keyboard]\nmatch = \"*\"",
            "line 2: write [[keyboard]] with two brackets",
        ),
        (
            "version = 1\n[[keyboard]]\n[keyboard.keys]\nA.tap = \"B\"",
            "line 4: write it in one line: A = { ... }",
        ),
        (
            "version = 1\n[[keyboard]]\n[keyboard.keys]\nA = { layer = \"!nav\" }",
            "line 4: \"!nav\" cannot be the name",
        ),
        (
            "version = 1\n[[keyboard]]\n[keyboard.keys]\nA = { once = \"B\" }",
            "line 4: \"once\" takes a modifier: LCtrl",
        ),
        (
            "version = 1\n[[keyboard]]\n[keyboard.keys]\nA = \"B+B\"",
            "line 4: \"B\" is twice in it",
        ),
        (
            "version = 1\n[[keyboard]]\n[keyboard.keys]\nA = \"1\"",
            "line 4: there is no key \"1\"; did you mean \"Num1\"?",
        ),
        (
            "version = 1\n[[keyboard]]\nmatch = \"usb*\"\n\n[[keyboard]]\nmatch = \"USB*pad\"",
            "line 5: this [[keyboard]] is never used: the one in line 2",
        ),
        (
            "version = 1\n[[keyboard]]\n[[keyboard.when]]\nlayer = \"!a\"",
            "line 3: this [[keyboard.when]] has no",
        ),
        (
            "version = 1\n[[keyboard]]\nchord_within = \"5\"",
            "line 3: \"chord_within\" takes milliseconds, 0 to 65535",
        ),
        (
            "version = 1\n[[keyboard]]\n[keyboard.keys]\n\"J+Kk\" = \"A\"",
            "line 4: there is no key \"Kk\"; did you mean \"K\"?",
        ),
        (
            "version = 1\n[[keyboard]]\n[keyboard.keys]\n\"J+J\" = \"A\"",
            "line 4: J is twice in the chord J+J",
        ),
        (
            "version = 1\n[[keyboard]]\n[keyboard.keys]\n\"J+K\" = { once = \"LShift\" }",
            "line 4: J+K is a chord, which cannot be tapped and held or wait",
        ),
        (
            "version = 1\n[[keyboard]]\n[keyboard.keys]\n\"J+K\" = \"A\"\n\"K+J\" = \"B\"",
            "line 5: line 4 already says what K+J does then",
        ),
        (
            "version = 1\n[[keyboard]]\nchord_within = 0\n[keyboard.keys]\n\"J+K\" = \"A\"",
            "line 5: 0 ms for chords leaves no time to press J+K together",
        ),
        (
            "version = 1\n[[keyboard]]\n[keyboard.keys]\n\"A+B+C+D+E+F+G+H+I+J+K\" = \"A\"",
            "line 4: a chord has at most 10 keys",
        ),
        (
            "version = 1\n[[keyboard]]\nhands = 3",
            "line 3: \"hands\" is a table",
        ),
        (
            "version = 1\n[[keyboard]]\n[keyboard.hands]\nboth = [\"A\"]",
            "line 4: unknown setting \"both\"; expected left, right, either",
        ),
        (
            "version = 1\n[[keyboard]]\n[keyboard.hands]\nleft = [\"A\"]\nright = [\"A\"]",
            "line 5: A is given a hand twice",
        ),
        (
            "version = 1\n[[keyboard]]\n[keyboard.keys]\nA = { hold = \"B\", typing = \"x\" }",
            "line 4: \"typing\" is \"decides\", \"at_once\", \"ignored\" or \"other_hand\"",
        ),
        (
            "version = 1\n[[keyboard]]\nexact_modifiers = 1",
            "line 3: \"exact_modifiers\" is true or false",
        ),
        (
            "version = 1\n[[keyboard]]\n[keyboard.keys]\nA = \"!Ctrl+B\"",
            "line 4: only \"!Shift+\" can stand in front of a key",
        ),
        (
            "version = 1\n[[keyboard]]\n[keyboard.keys]\nA = \"!Shift+RShift+B\"",
            "line 4: \"!Shift+RShift+B\" asks for Shift and for no Shift",
        ),
        (
            "version = 1\n[[keyboard]]\n[keyboard.keys]\nA = { hold = \"B\", after = \"no\" }",
            "line 4: \"after\" takes milliseconds, 0 to 65535, or \"never\"",
        ),
        (
            "version = 1\n[[keyboard]]\n[[keyboard.when]]\nheld = \"LCtrl\"\n[keyboard.when.keys]\nA = \"B\"",
            "line 4: \"held\" takes Shift, Ctrl, Alt or Meta",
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
            "line 13: \"afterr\" {start} did you mean \"after\"?"
        )]
    );
    assert_eq!(
        with("timeout"),
        [format!(
            "line 13: \"timeout\" {start} these do: tap, after, typing, pause"
        )]
    );
}

#[test]
fn conditions_that_cannot_be_meant() {
    let twice = format!("{GOOD}\n[[keyboard.when]]\nlayer = [\"!game\", \"nav\"]\n[keyboard.when.keys]\nH = \"Up\"\n");
    assert_eq!(
        problems(&twice),
        ["line 44: line 27 already says what H does then"]
    );
    let language = GOOD.replace("\"ja\"", "\"Japanese\"");
    let says = "line 31: \"Japanese\" is not a language tag such as \"ja\" or \"en-US\"";
    assert_eq!(problems(&language), [says]);
    let same = format!(
        "{GOOD}\n[[keyboard.when]]\nlanguage = \"ja-JP\"\nime = true\ndevice = \"*NUMpad*\"\n[keyboard.when.keys]\nJ = \"Up\"\n"
    );
    assert_eq!(
        problems(&same),
        ["line 46: line 34 already says what J does then"]
    );
}

#[test]
fn conditions_that_exclude_each_other_are_noted() {
    for condition in [
        "layer = [\"nav\", \"!nav\"]",
        "layer = \"nav\"\nheld = [\"Ctrl\", \"!Ctrl\"]",
        "layer = \"nav\"\nlanguage = [\"ja\", \"ko\"]",
    ] {
        let keymap = parse(&GOOD.replace("layer = [\"nav\", \"!game\"]", condition)).unwrap();
        let notes = keyrx_config::notes(&keymap);
        assert!(
            notes.iter().any(|n| n.message.contains("never do")),
            "{notes:?}"
        );
    }
    // The one thing to know about the good file.
    let notes = keyrx_config::notes(&parse(GOOD).unwrap());
    let notes: Vec<_> = notes.iter().map(ToString::to_string).collect();
    let says = "line 21: J+K is also the beginning of J+K+L (line 22), so it comes up to 60 ms \
                after the first key";
    assert_eq!(notes, [says]);
}

#[test]
fn part_of_a_millisecond_cannot_be_written() {
    let mut keymap = parse(GOOD).unwrap();
    let mut rule = keymap.blocks[0].rules()[0].clone();
    rule.action = keyrx_engine::Action::Once {
        modifier: rule.key,
        timeout: 500,
        limit: 0,
    };
    keymap.blocks = vec![keyrx_engine::Block::new("*".into(), vec![rule])];
    assert_eq!(
        write(&keymap),
        Err(keyrx_config::WriteError::NotMillis(500))
    );
}

#[test]
fn a_layer_only_its_own_keys_switch_on_is_noted() {
    let text = "version = 1\n[[keyboard]]\n[[keyboard.when]]\nlayer = \"nav\"\n\
        [keyboard.when.keys]\nA = { layer = \"nav\" }\n";
    let notes = keyrx_config::notes(&parse(text).unwrap());
    assert_eq!(notes.len(), 1);
    assert!(notes[0]
        .to_string()
        .starts_with("line 6: layer \"nav\" is only"));
}

#[test]
fn times_that_leave_nothing_to_tap_are_noted() {
    for rule in [
        "{ tap = \"A\", hold = \"LCtrl\", after = 0 }",
        "{ once = \"LShift\", after = 0 }",
    ] {
        let text = format!("version = 1\n[[keyboard]]\n[keyboard.keys]\nA = {rule}\n");
        let notes = keyrx_config::notes(&parse(&text).unwrap());
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].to_string().starts_with("line 4: after = 0 is"));
    }
}

#[test]
fn hands_that_change_nothing_are_noted() {
    let notes = |keys: &str| {
        let text = format!("version = 1\n[[keyboard]]\n{keys}");
        let notes = keyrx_config::notes(&parse(&text).unwrap());
        notes.iter().map(ToString::to_string).collect::<Vec<_>>()
    };
    let unused = notes("[keyboard.hands]\nleft = [\"H\"]\n");
    assert!(
        unused[0].contains("which hand types a key does nothing"),
        "{unused:?}"
    );
    let thumb =
        "[keyboard.keys]\nSpace = { tap = \"Space\", hold = \"LCtrl\", typing = \"other_hand\" }\n";
    let either = notes(thumb);
    assert!(
        either[0].starts_with("line 4: this key belongs to neither hand"),
        "{either:?}"
    );
    let told = notes(&format!("{thumb}[keyboard.hands]\nleft = [\"Space\"]\n"));
    assert_eq!(told, [""; 0]);
}
