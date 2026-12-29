//! What a page gets from the engine.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]
use super::keeper::{AGE, MOST};
use super::{action_kinds, fits, keymap_of, readable_keys, shape, text_of, Keeper, Lab};

const LAYOUT: &str = "version = 1\n[[keyboard]]\nmatch = \"*\"\n[keyboard.keys]\n\
    Space = { tap = \"Space\", hold = \"LCtrl\" }\nCapsLock = { toggle = \"nav\" }\n\
    [[keyboard.when]]\nlayer = \"nav\"\n[keyboard.when.keys]\nH = \"Left\"\n";

#[test]
fn typing_goes_on_after_a_change_of_configuration() {
    let mut lab = Lab::new(LAYOUT, "test", false).unwrap();
    lab.key(5_000_000.0, "CapsLock", true).unwrap();
    lab.key(5_050_000.0, "CapsLock", false).unwrap();
    let recording = lab.recording(false).unwrap();

    let mut next = Lab::new(LAYOUT, "test", false).unwrap();
    next.load(&recording, 9_000_000.0).unwrap();
    assert_eq!(next.layers_on(), r#"["nav"]"#);
    assert_eq!(
        next.key(9_000_500.0, "H", true).unwrap(),
        r#"[["Left",true]]"#
    );
    next.key(9_100_000.0, "H", false).unwrap();
    next.key(9_200_000.0, "Space", true).unwrap();
    assert_eq!(next.next_deadline(), Some(9_400_000.0));

    let text = next.recording(false).unwrap();
    let times = text.lines().skip(1).map(|line| {
        let first = line.trim_start_matches('[').split(',').next().unwrap();
        first.parse::<u64>().unwrap()
    });
    assert!(times.is_sorted(), "{text}");
}

#[test]
fn a_recording_can_be_longer_than_the_page_is_open() {
    let head = r#"{"keyrx_recording":3,"masked":true,"keyboards":[["k"]]}"#;
    let old = format!("{head}\n[0,0,\"#0\",1]\n[60000000,0,\"#0\",0]\n");
    let mut lab = Lab::new(LAYOUT, "test", false).unwrap();
    lab.load(&old, 5_000_000.0).unwrap();
    lab.key(5_000_000.0, "Space", true).unwrap();
    assert_eq!(lab.next_deadline(), Some(5_200_000.0));
    assert_eq!(lab.advance(5_200_000.0), r#"[["LCtrl",true]]"#);
    // Now it names keys.
    let text = lab.recording(false).unwrap();
    assert!(text.contains(r#""masked":false"#), "{text}");
}

#[test]
fn typing_goes_on_with_the_rules_of_this_keyboard() {
    let two = "version = 1\n[[keyboard]]\nmatch = \"Travel*\"\n[keyboard.keys]\nA = \"B\"\n\
        [[keyboard]]\nmatch = \"*\"\n[keyboard.keys]\nA = \"C\"\n";
    let mut desk = Lab::new(two, "Desk", false).unwrap();
    assert_eq!(desk.key(0.0, "A", true).unwrap(), r#"[["C",true]]"#);
    desk.key(1000.0, "A", false).unwrap();
    let typed = desk.recording(false).unwrap();
    let press = |go_on: bool| {
        let mut lab = Lab::new(two, "travel 2", false).unwrap();
        let done = if go_on {
            lab.go_on(&typed, 5000.0)
        } else {
            lab.load(&typed, 5000.0)
        };
        done.unwrap();
        lab.key(9000.0, "A", true).unwrap()
    };
    assert_eq!(press(true), r#"[["B",true]]"#);
    assert_eq!(press(false), r#"[["C",true]]"#);
    assert!(fits("travel 2", "Travel*") && !fits("Desk", "Travel*"));
}

#[test]
fn what_was_sent_is_told_in_order() {
    let once =
        "version = 1\n[[keyboard]]\nmatch = \"*\"\n[keyboard.keys]\nA = { once = \"LShift\" }\n";
    let mut lab = Lab::new(once, "test", false).unwrap();
    for (at, key, press) in [
        (0.0, "A", true),
        (1e4, "A", false),
        (2e4, "S", true),
        (3e4, "S", false),
    ] {
        lab.key(at, key, press).unwrap();
    }
    let sent = lab.sent();
    assert!(sent.starts_with(r#"[["LShift",true],["S",true]"#), "{sent}");
    assert!(sent.contains(r#"["LShift",false]"#), "{sent}");
    let plain = r#"{"keyboards":[]}"#;
    assert!(lab.sent_of(plain).unwrap().starts_with(r#"[["A",true]"#));
}

#[test]
fn while_no_application_is_named_no_rule_for_one_applies() {
    let rules = "version = 1\n[[keyboard]]\n[[keyboard.when]]\napp = \"!game\"\n\
                 [keyboard.when.keys]\nA = \"B\"\n";
    let mut lab = Lab::of(&keymap_of(rules).unwrap(), "test", false).unwrap();
    let steps = [("", "A"), ("mail", "B"), ("game", "A"), ("", "A")];
    for (at, (name, typed)) in (1_u32..).zip(steps) {
        let at = f64::from(at) * 100_000.0;
        lab.app(at, name);
        let sent = lab.key(at, "A", true).unwrap();
        lab.key(at + 50_000.0, "A", false).unwrap();
        assert_eq!(sent, format!("[[\"{typed}\",true]]"), "{name}");
    }
    let cards = lab.cards().unwrap();
    assert_eq!(cards.matches("application not known").count(), 4, "{cards}");
}

const EVERYTHING: &str = "version = 1\n[[keyboard]]\nmatch = \"HHKB*\"\nchord_within = 70\nexact_modifiers = true\n[keyboard.hands]\nleft = [\"Y\"]\neither = [\"B\"]\n[keyboard.keys]\n\
    A = \"LCtrl+C\"\nB = { type = [\"A\", \"A\"] }\nC = { layer = \"x\" }\n\
    D = { toggle = \"y\" }\nE = { hold = \"LCtrl\", after = 150, typing = \"ignored\" }\n\
    F = { tap = \"F\", hold_layer = \"x\" }\nG = { once = \"LShift\", within = 900, after = 300 }\n\
    I = { tap = \"I\", hold = \"LAlt\", typing = \"other_hand\", pause = 120 }\n\
    L = \"!Shift+Quote\"\nM = { tap = \"LCtrl+M\", hold_layer = \"x\", after = \"never\", typing = \"at_once\" }\n\
    \"J+K\" = \"Escape\"\n\
    [[keyboard.when]]\nlayer = [\"x\", \"!y\"]\nime = true\nlanguage = [\"ja\", \"!en\"]\n\
    device = \"*7\"\napp = [\"code*\", \"!*private*\"]\nheld = [\"Ctrl\", \"!Shift\"]\n[keyboard.when.keys]\nH = \"Left\"\n";

#[test]
fn a_screen_gets_and_gives_back_every_kind_of_rule() {
    let json = keymap_of(EVERYTHING).unwrap();
    let text = text_of(&json).unwrap();
    let again = keymap_of(&text).unwrap();
    let without_lines = |json: &str| {
        let mut shape: shape::KeymapShape = serde_json::from_str(json).unwrap();
        let rules = shape.keyboards.iter_mut().flat_map(|b| &mut b.rules);
        rules.for_each(|r| r.line = 0);
        shape
    };
    assert_eq!(without_lines(&json), without_lines(&again));
    let block = without_lines(&json).keyboards.remove(0);
    assert_eq!((block.chord_within, block.hands.len()), (70, 2));
    for kind in serde_json::from_str::<Vec<String>>(&action_kinds()).unwrap() {
        assert!(json.contains(&format!("\"do\":\"{kind}\"")), "{kind}");
    }
}

#[test]
fn explanations_name_the_number_of_the_rule() {
    let json = keymap_of(LAYOUT).unwrap();
    let mut lab = Lab::of(&json, "test", false).unwrap();
    lab.key(0.0, "CapsLock", true).unwrap();
    lab.key(50_000.0, "CapsLock", false).unwrap();
    lab.key(90_000.0, "H", true).unwrap();
    let cards = lab.cards().unwrap();
    assert!(cards.contains("[line 3]"), "{cards}");
    assert_eq!(readable_keys(&json).unwrap(), r#"["Space"]"#);
}

/// A panic would end the engine of the page for good.
#[test]
fn a_typo_is_a_problem_with_its_line() {
    let text = LAYOUT.replace("\", hold = \"LCtrl\"", "\" hold = ");
    assert_ne!(text, LAYOUT);
    let said = super::problems(&text);
    assert!(said.contains("\"line\":5"), "{said}");
    assert!(Lab::new(&text, "test", false).is_err());
}

#[test]
fn every_card_has_what_the_engine_decided() {
    let mut lab = Lab::new(LAYOUT, "test", false).unwrap();
    lab.key(0.0, "Space", true).unwrap();
    lab.advance(300_000.0);
    lab.key(400_000.0, "Space", false).unwrap();
    let cards: serde_json::Value = serde_json::from_str(&lab.cards().unwrap()).unwrap();
    let facts = cards.pointer("/0/facts").unwrap().as_array().unwrap();
    let is = |f: &serde_json::Value, field: &str, value: &str| f.get(field).unwrap() == value;
    let hold = facts.iter().find(|f| is(f, "what", "decided")).unwrap();
    assert!(is(hold, "outcome", "hold") && is(hold, "why", "time_up"));
    let rule = serde_json::json!({"block": 0, "rule": 0});
    assert_eq!(hold.get("rule").unwrap(), &rule);
}

#[test]
fn the_page_forgets_when_the_service_does() {
    let service = include_str!("../../host/src/memory.rs");
    let number = |name: &str| {
        let line = service.lines().find(|l| l.starts_with(name)).unwrap();
        let digits: String = line
            .split('=')
            .nth(1)
            .unwrap()
            .chars()
            .filter(char::is_ascii_digit)
            .collect();
        digits.parse::<u64>().unwrap()
    };
    assert_eq!(number("const AGE"), AGE);
    assert_eq!(number("const MOST"), MOST as u64);

    let mut keeper = Keeper::start(&keymap_of(LAYOUT).unwrap(), "test", 5e6).unwrap();
    let tap = |k: &mut Keeper, at: f64, name: &str| {
        k.key(at * 1e6, name, true).unwrap();
        k.key(at * 1e6 + 9e4, name, false).unwrap();
    };
    tap(&mut keeper, 10.0, "A");
    tap(&mut keeper, 60.0, "B");
    keeper.passes(129e6);
    assert_eq!(keeper.count(), 2);
    // Nobody types any more.
    keeper.passes(131e6);
    assert_eq!(keeper.count(), 1);
    assert!(!keeper.recording(false).unwrap().contains("\"A\""));
    keeper.passes(181e6);
    assert_eq!(keeper.count(), 0);
    tap(&mut keeper, 200.0, "S");
    assert!(!keeper.recording(true).unwrap().contains("\"S\""));
}

/// What the window does with its draft when the file changed meanwhile.
#[test]
fn a_draft_is_kept_as_changes() {
    use super::edit::{apply, changes, edit, inverse, rebase};
    let value = |text: &str| serde_json::from_str::<serde_json::Value>(text).unwrap();
    let base = keymap_of(LAYOUT).unwrap();
    let draft = LAYOUT
        .replace("hold = \"LCtrl\"", "hold = \"LAlt\", after = 150")
        .replace("H = \"Left\"\n", "H = \"Left\"\n\"J+K\" = \"Escape\"\n")
        .replace(
            "match = \"*\"\n",
            "match = \"*\"\nchord_within = 60\nexact_modifiers = true\nhands.left = [\"B\"]\n",
        );
    let pad =
        "\n[[keyboard]]\nmatch = \"*pad\"\n[keyboard.keys]\nA = \"B\"\n[[keyboard]]\nmatch = \"*\"";
    let draft = draft.replace("\n[[keyboard]]\nmatch = \"*\"", pad);
    let draft = keymap_of(&draft).unwrap();

    let list = changes(&base, &draft).unwrap();
    let kinds: Vec<String> = value(&list)
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["what"].as_str().unwrap().to_owned())
        .collect();
    for kind in [
        "rule",
        "chord_within",
        "exact_modifiers",
        "hand",
        "keyboard",
    ] {
        assert!(kinds.iter().any(|k| k == kind), "{kind} in {list}");
    }
    let made = apply(&base, &list).unwrap();
    assert_eq!(changes(&made, &draft).unwrap(), "[]");
    let undone = apply(&made, &inverse(&list).unwrap()).unwrap();
    assert_eq!(changes(&undone, &base).unwrap(), "[]");

    let theirs = LAYOUT
        .replace("CapsLock =", "F1 = \"F2\" # mine\nCapsLock =")
        .replace("hold = \"LCtrl\"", "hold = \"LShift\"");
    let fitted = value(&rebase(&list, &keymap_of(&theirs).unwrap()).unwrap());
    let fight = &fitted["conflicts"][0];
    assert_eq!(fight["options"], serde_json::json!(["hold"]));
    assert_eq!(fight["there"]["rule"]["do"], "tap_hold");
    let mine = &fight["mine"];
    assert_eq!(mine["now"]["hold"]["key"], "LAlt", "{mine}");
    assert_eq!(mine["was"]["hold"]["key"], "LShift", "{mine}");
    let done = value(&edit(&theirs, &fitted["applies"].to_string()).unwrap());
    let text = done["text"].as_str().unwrap();
    assert!(
        text.contains("F1 = \"F2\" # mine\n") && text.contains("Escape"),
        "{text}"
    );
    assert_eq!(done["removed"], serde_json::json!([]));

    let f1 =
        r#"[{"what":"rule","match":"*","key":"F1","was":{"do":"keys","keys":["F2"]},"now":null}]"#;
    let done = value(&edit(&theirs, f1).unwrap());
    assert_eq!(done["removed"][0]["text"], "# mine");
    assert_eq!(done["removed"][0]["rule"]["key"], "F1");
    let error = value(&edit(LAYOUT, f1).unwrap_err());
    assert_eq!(
        (&error["why"], &error["there"]["rule"]),
        (&"unfit".into(), &serde_json::Value::Null)
    );
    assert_eq!(
        value(&edit("version = ", f1).unwrap_err())["why"],
        "not_read"
    );

    // An order that is not the usual one.
    let (ime, app) = (
        "ime = true\nkeys.A = \"B\"\n",
        "app = [\"x\"]\nkeys.A = \"C\"\n",
    );
    let two = |a: &str, b: &str| {
        keymap_of(&format!(
            "{LAYOUT}[[keyboard.when]]\n{a}[[keyboard.when]]\n{b}"
        ))
        .unwrap()
    };
    let (one, other) = (two(ime, app), two(app, ime));
    let list = changes(&one, &other).unwrap();
    assert!(list.contains("_before"), "{list}");
    assert_eq!(changes(&apply(&one, &list).unwrap(), &other).unwrap(), "[]");
}

#[test]
fn a_file_is_looked_at_as_it_was_then() {
    let config = "version = 1\n[[keyboard]]\n[keyboard.keys]\nA = { tap = \"B\", hold = \"LCtrl\", after = 200 }\n";
    let mut typed = Lab::new(config, "x", false).unwrap();
    typed.key(5_000.0, "A", true).unwrap();
    let file = typed.recording(false).unwrap();
    let kind = |until: f64| {
        let mut lab = Lab::new(config, "x", false).unwrap();
        lab.look_at(&file, until).unwrap();
        let cards: serde_json::Value = serde_json::from_str(&lab.cards().unwrap()).unwrap();
        cards[0]["kind"].as_str().unwrap().to_owned()
    };
    assert_eq!(
        (kind(0.0), kind(199_999.0)),
        ("undecided".into(), "undecided".into())
    );
    assert_eq!(kind(200_000.0), "hold");
}
