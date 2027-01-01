//! What the viewer receives from one simulated keyboard.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use serde_json::{json, Value};

use super::Inspector;

const CONTEXT: &str = r#"{
    "layers": [], "ime": true, "language": "ja-JP",
    "app": null, "device": "Desk 7", "held": []
}"#;

fn parse(text: String) -> Value {
    serde_json::from_str(&text).unwrap()
}

fn key(view: &mut Inspector, at: f64, name: &str, pressed: bool) -> Value {
    parse(view.key(at, name, pressed).unwrap())
}

fn idle() -> Value {
    json!({"key":null, "rule":null, "choice":null, "active_chords":null, "sent":[], "outcome":null})
}

const TWO_BLOCKS: &str = r#"
version = 1
[[keyboard]]
match = "Desk*"
keys.H = "A"
[[keyboard]]
match = "Travel*"
[keyboard.keys]
H = "B"
"J+K" = "Escape"
LShift = "Z"
CapsLock = { toggle = "nav" }
[[keyboard.when]]
layer = "nav"
keys.H = "C"
[[keyboard.when]]
layer = "nav"
ime = true
language = "ja"
device = "*7"
app = "code*"
held = ["Shift", "Ctrl"]
keys.H = "Left"
[[keyboard.when]]
ime = true
app = "!game"
held = "Alt"
keys.U = "Up"
"#;
#[test]
fn selected_block_keeps_rule_numbers_and_uses_the_device_in_conditions() {
    let mut context: Value = serde_json::from_str(CONTEXT).unwrap();
    context["layers"] = json!(["nav"]);
    context["held"] = json!(["Ctrl", "Shift"]);
    let view = Inspector::new(TWO_BLOCKS, 1, &context.to_string()).unwrap();
    let board = parse(view.board());
    assert_eq!(board["layers"], json!(["nav"]));
    assert_eq!(board["chords"], json!([]));
    let keys = &board["keys"];
    assert!(keys.get("J").is_none() && keys.get("K").is_none());
    assert_eq!(
        keys["H"],
        json!({"rule":4, "candidates":[
            {"rule":5,"failed":4}, {"rule":4,"failed":null}, {"rule":0,"failed":null}
        ]})
    );
    assert_eq!(
        keys["U"],
        json!({"rule":null, "candidates":[{"rule":6,"failed":1}]})
    );

    context["app"] = json!("Code.exe");
    let mut view = Inspector::new(TWO_BLOCKS, 1, &context.to_string()).unwrap();
    let board = parse(view.board());
    assert_eq!(board["keys"]["H"]["rule"], 5);
    assert_eq!(
        key(&mut view, 1.0, "H", true),
        json!({
            "key":"H", "rule":5, "choice":board["keys"]["H"], "active_chords":[1], "sent":["Left"], "outcome":null
        })
    );
    key(&mut view, 2.0, "CapsLock", true);
    assert_eq!(parse(view.board())["keys"]["H"]["rule"], 0);
}

const TIMING: &str = r#"
version = 1
[[keyboard]]
[keyboard.keys]
Space = { tap = "Enter", hold = "LCtrl", after = 200 }
F = { tap = "F", hold_layer = "nav", after = "never", typing = "at_once" }
[[keyboard.when]]
layer = "nav"
keys.H = "Left"
[[keyboard.when]]
held = "Ctrl"
keys.H = "Home"
"#;
#[test]
fn tap_and_hold_use_page_microseconds_and_leave_no_previous_answer() {
    let mut view = Inspector::new(TIMING, 0, CONTEXT).unwrap();
    let board = parse(view.board());
    let space = &board["keys"]["Space"];
    assert_eq!(
        key(&mut view, 5e6, "Space", true),
        json!({
            "key":"Space", "rule":0, "choice":space, "active_chords":[], "sent":[], "outcome":"waiting"
        })
    );
    assert_eq!(view.next_deadline(), Some(5_200_000.0));
    assert_eq!(parse(view.advance(5_199_999.0)), idle());
    assert_eq!(
        key(&mut view, 5_199_999.0, "Space", false),
        json!({
            "key":"Space", "rule":0, "choice":space, "active_chords":[], "sent":["Enter"], "outcome":"tap"
        })
    );
    assert_eq!(view.next_deadline(), None);
    key(&mut view, 6e6, "Space", true);
    assert_eq!(
        parse(view.advance(6_200_000.0)),
        json!({
            "key":"Space", "rule":0, "choice":space, "active_chords":[], "sent":["LCtrl"], "outcome":"hold"
        })
    );
    assert_eq!(parse(view.board())["keys"]["H"]["rule"], 3);
    assert_eq!(key(&mut view, 7e6, "Space", false), idle());
    assert_eq!(parse(view.advance(8e6)), idle());
}
#[test]
fn a_hold_with_no_timer_starts_on_the_next_press() {
    let mut view = Inspector::new(TIMING, 0, CONTEXT).unwrap();
    let board = parse(view.board());
    assert_eq!(key(&mut view, 0.0, "F", true)["outcome"], "waiting");
    assert_eq!(view.next_deadline(), None);
    assert_eq!(parse(view.advance(9e6)), idle());
    assert_eq!(parse(view.board())["layers"], json!([]));
    assert_eq!(
        key(&mut view, 1e7, "H", true),
        json!({
            "key":"H", "rule":2, "active_chords":[], "sent":["Left"], "outcome":null,
            "choice":{"rule":2,"candidates":[{"rule":2,"failed":null},{"rule":3,"failed":0}]}
        })
    );
    assert_eq!(parse(view.board())["layers"], json!(["nav"]));
    key(&mut view, 2e7, "F", false);
    assert_eq!(parse(view.board())["layers"], json!([]));

    key(&mut view, 3e7, "H", false);
    key(&mut view, 4e7, "F", true);
    assert_eq!(
        key(&mut view, 5e7, "F", false),
        json!({"key":"F", "rule":1, "choice":board["keys"]["F"], "active_chords":[], "sent":["F"], "outcome":"tap"})
    );
}

fn home_with_ctrl() -> Value {
    json!({
        "key":"H", "rule":3, "active_chords":[], "sent":["LCtrl","Home"], "outcome":null,
        "choice":{"rule":3,"candidates":[{"rule":2,"failed":0},{"rule":3,"failed":null}]}
    })
}
#[test]
fn a_resumed_press_wins_even_when_its_release_follows_in_the_same_call() {
    let mut view = Inspector::new(TIMING, 0, CONTEXT).unwrap();
    key(&mut view, 0.0, "Space", true);
    assert_eq!(
        key(&mut view, 1.0, "H", true),
        json!({
            "key":"H", "rule":null, "choice":null, "active_chords":null, "sent":[], "outcome":"waiting"
        })
    );
    assert_eq!(key(&mut view, 2.0, "H", false), home_with_ctrl());
}

#[test]
fn a_timer_can_resolve_a_queued_key_without_another_input() {
    let mut view = Inspector::new(TIMING, 0, CONTEXT).unwrap();
    key(&mut view, 0.0, "Space", true);
    key(&mut view, 1.0, "H", true);
    assert_eq!(parse(view.advance(200_000.0)), home_with_ctrl());
    assert_eq!(parse(view.advance(200_000.0)), idle());
}

#[test]
fn a_chord_and_a_timeout_identify_the_first_input() {
    let text = r#"
version = 1
[[keyboard]]
chord_within = 40
[keyboard.keys]
"J+K" = "Escape"
K = { type = ["A", "A"] }
"#;
    let mut view = Inspector::new(text, 0, CONTEXT).unwrap();
    let board = parse(view.board());
    assert_eq!(key(&mut view, 0.0, "K", true)["outcome"], "waiting");
    assert_eq!(view.next_deadline(), Some(40_000.0));
    assert_eq!(
        key(&mut view, 1.0, "J", true),
        json!({
            "key":"K", "rule":0, "choice":board["keys"]["K"], "active_chords":[0], "sent":["Escape"], "outcome":"chord"
        })
    );
    key(&mut view, 2.0, "J", false);
    key(&mut view, 3.0, "K", false);
    key(&mut view, 4.0, "K", true);
    assert_eq!(
        parse(view.advance(40_004.0)),
        json!({
            "key":"K", "rule":1, "choice":board["keys"]["K"], "active_chords":[0], "sent":["A","A"], "outcome":null
        })
    );
    assert_eq!(view.next_deadline(), None);
}

#[test]
fn one_shot_expires_and_an_ordinary_key_passes_through() {
    let text = r#"
version = 1
[[keyboard]]
keys.A = { once = "LShift", within = 500 }
[[keyboard.when]]
held = "Shift"
keys.A = "B"
"#;
    let mut view = Inspector::new(text, 0, CONTEXT).unwrap();
    let press = key(&mut view, 0.0, "A", true);
    assert_eq!(press["choice"]["rule"], 0);
    assert_eq!(parse(view.board())["keys"]["A"]["rule"], 1);
    let release = key(&mut view, 1.0, "A", false);
    assert_eq!(release["outcome"], "latched");
    assert_eq!(release["choice"], press["choice"]);
    let expired = parse(view.advance(500_001.0));
    assert_eq!(expired["outcome"], "expired");
    assert_eq!(expired["choice"], press["choice"]);
    assert_eq!(expired["rule"], 0);
    assert_eq!(
        key(&mut view, 6e5, "B", true),
        json!({
            "key":"B", "rule":null, "choice":null, "active_chords":[], "sent":["B"], "outcome":null
        })
    );
    assert_eq!(key(&mut view, 7e5, "B", true), idle());
    assert_eq!(key(&mut view, 8e5, "B", false), idle());
}

#[test]
fn a_toggle_keeps_the_failures_before_and_after_the_winning_rule() {
    let text = r#"
version = 1
[[keyboard]]
keys.A = "Escape"
[[keyboard.when]]
ime = true
keys.A = { toggle = "nav" }
[[keyboard.when]]
layer = "nav"
keys.A = "Left"
[[keyboard.when]]
layer = "nav"
ime = true
keys.A = "Right"
"#;
    let mut view = Inspector::new(text, 0, CONTEXT).unwrap();
    let before = parse(view.board());
    let press = key(&mut view, 0.0, "A", true);
    assert_eq!(press["rule"], 1);
    assert_eq!(press["choice"], before["keys"]["A"]);
    let candidates = &press["choice"]["candidates"];
    assert!(candidates[0]["failed"].is_number());
    assert_eq!(candidates[2], json!({"rule":2,"failed":0}));
    let after = parse(view.board());
    assert_eq!(after["layers"], json!(["nav"]));
    assert_eq!(after["keys"]["A"]["rule"], 3);
}

#[test]
fn passing_a_modifier_through_can_change_its_own_conditions() {
    let text = r#"
version = 1
[[keyboard]]
[[keyboard.when]]
held = "Shift"
keys.LShift = "A"
"#;
    let mut view = Inspector::new(text, 0, CONTEXT).unwrap();
    let press = key(&mut view, 0.0, "LShift", true);
    assert_eq!(
        press["choice"],
        json!({"rule":null,"candidates":[{"rule":0,"failed":0}]})
    );
    assert_eq!(parse(view.board())["keys"]["LShift"]["rule"], 0);
}

#[test]
fn a_queued_toggle_sees_the_hold_before_switching_layers() {
    let text = r#"
version = 1
[[keyboard]]
keys.Space = { tap = "Space", hold = "LCtrl", after = 200 }
[[keyboard.when]]
held = "Ctrl"
keys.A = { toggle = "nav" }
[[keyboard.when]]
held = "Ctrl"
layer = "nav"
keys.A = "B"
"#;
    let mut view = Inspector::new(text, 0, CONTEXT).unwrap();
    key(&mut view, 0.0, "Space", true);
    key(&mut view, 1.0, "A", true);
    let decision = parse(view.advance(200_000.0));
    assert_eq!(decision["rule"], 1);
    assert_eq!(decision["choice"]["rule"], 1);
    let candidates = &decision["choice"]["candidates"];
    assert_eq!(candidates[0]["rule"], 2);
    assert!(candidates[0]["failed"].is_number());
    assert_eq!(candidates[1], json!({"rule":1,"failed":null}));
    assert_eq!(parse(view.board())["keys"]["A"]["rule"], 2);
}

#[test]
fn chord_priority_groups_complete_key_sets_even_on_inactive_layers() {
    let text = r#"
version = 1
[[keyboard]]
[keyboard.keys]
"J+K" = "Escape"
"J+K+L" = "Tab"
"J+L" = "Enter"
A = { layer = "nav" }
B = { layer = "edit" }
[[keyboard.when]]
layer = "nav"
[keyboard.when.keys]
"K+J" = "Left"
"K+L+J" = "Up"
[[keyboard.when]]
layer = "edit"
keys."J+K" = "Right"
"#;
    let mut view = Inspector::new(text, 0, CONTEXT).unwrap();
    let board = parse(view.board());
    assert_eq!(board["chords"], json!([[5, 7, 0], [6, 1]]));
    assert!(board["keys"].get("J").is_none());
    assert_eq!(board["active_chords"], json!([0, 1, 2]));
    key(&mut view, 0.0, "A", true);
    key(&mut view, 1.0, "B", true);
    assert_eq!(parse(view.board())["chords"], board["chords"]);
    key(&mut view, 2.0, "J", true);
    key(&mut view, 3.0, "K", true);
    let chord = parse(view.advance(60_000.0));
    assert_eq!(chord["rule"], board["chords"][0][0]);
    assert_eq!(chord["sent"], json!(["Left"]));
    assert_eq!(chord["active_chords"], parse(view.board())["active_chords"]);
    assert_eq!(chord["active_chords"][0], 5);
    assert_eq!(chord["choice"], Value::Null);
}

#[test]
fn hold_and_passthrough_report_chords_at_selection_time() {
    let text = r#"
version = 1
[[keyboard]]
keys.A = { tap = "Tab", hold_layer = "nav", after = 100 }
[[keyboard.when]]
layer = "nav"
keys."A+K" = "Right"
"#;
    let mut view = Inspector::new(text, 0, CONTEXT).unwrap();
    key(&mut view, 0.0, "A", true);
    let held = parse(view.advance(100_000.0));
    assert_eq!(held["outcome"], "hold");
    assert_eq!(held["active_chords"], json!([]));
    assert_eq!(parse(view.board())["active_chords"], json!([1]));
    assert_eq!(
        key(&mut view, 100_001.0, "D", true)["active_chords"],
        json!([1])
    );
}

#[test]
fn invalid_inputs_are_errors() {
    assert!(Inspector::new("", 0, CONTEXT).is_err());
    assert!(Inspector::new(TIMING, 1, CONTEXT).is_err());
    assert!(Inspector::new(TIMING, 0, "{").is_err());
    let mut context: Value = serde_json::from_str(CONTEXT).unwrap();
    context["held"] = json!(["A"]);
    assert!(Inspector::new(TIMING, 0, &context.to_string()).is_err());
    let mut view = Inspector::new(TIMING, 0, CONTEXT).unwrap();
    assert!(view.key(0.0, "Unknown", true).is_err());
}

#[test]
fn a_chord_uses_the_modifier_before_cancelling_a_members_latch() {
    let text = r#"version = 1
[[keyboard]]
keys.A = { once = "LShift", within = 500 }
keys."A+K" = "Left"
[[keyboard.when]]
held = "Shift"
keys."A+K" = "Right"
"#;
    let mut view = Inspector::new(text, 0, CONTEXT).unwrap();
    key(&mut view, 0.0, "A", true);
    key(&mut view, 1.0, "A", false);
    key(&mut view, 2.0, "A", true);
    let chord = key(&mut view, 3.0, "K", true);
    assert_eq!(chord["rule"], 2);
    assert_eq!(chord["active_chords"], json!([2, 1]));
}
