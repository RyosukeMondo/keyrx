//! A trial is taken out of a file that somebody else saved meanwhile.
#![allow(clippy::unwrap_used, clippy::panic)]

use keyrx_config::take_back;

const WAS: &str =
    "version = 1\n[[keyboard]]\n[keyboard.keys]\n# why A\nA = \"B\" # mine\nC = \"D\"\n";

fn tried(from: &str, to: &str) -> String {
    let text = WAS.replace(from, to);
    assert_ne!(text, WAS);
    text
}

#[test]
fn what_went_comes_back_beside_what_was_added() {
    let wrote = tried("# why A\nA = \"B\" # mine\n", "");
    for now in [
        format!("{wrote}H = \"I\"\n"),
        format!("# theirs\n{wrote}"),
        wrote.replace("C = \"D\"", "C = \"D\" # theirs"),
    ] {
        let back = take_back(&now, &wrote, WAS).unwrap();
        assert!(back.contains("# why A\nA = \"B\" # mine\n"), "{back}");
        for line in now.lines() {
            assert!(back.contains(line), "{line} in {back}");
        }
    }
    assert_eq!(take_back(&wrote, &wrote, WAS).unwrap(), WAS);
}

#[test]
fn both_added_in_the_same_place() {
    // The last rule went, and theirs stands where it was.
    let wrote = tried("C = \"D\"\n", "");
    let back = take_back(&format!("{wrote}H = \"I\"\n"), &wrote, WAS).unwrap();
    assert_eq!(back, format!("{WAS}H = \"I\"\n"));
}

#[test]
fn nothing_when_both_wrote_the_same_rule() {
    let wrote = tried("C = \"D\"", "C = \"E\"");
    let now = wrote.replace("C = \"E\"", "C = \"F\"");
    assert_eq!(take_back(&now, &wrote, WAS), None);
    // Nor when the rule that the trial took out is there anew, otherwise.
    let wrote = tried("# why A\nA = \"B\" # mine\n", "");
    assert_eq!(take_back(&format!("{wrote}A = \"Z\"\n"), &wrote, WAS), None);
}

#[test]
fn nothing_that_would_mean_something_else() {
    // Their rule went under conditions that the trial had taken out.
    let was = "version = 1\n[[keyboard]]\n[keyboard.keys]\nCapsLock = { layer = \"nav\" }\n\n[[keyboard.when]]\nlayer = \"nav\"\n[keyboard.when.keys]\nH = \"Left\"\n";
    let wrote = "version = 1\n[[keyboard]]\n[keyboard.keys]\n";
    let now = format!("{wrote}Z = \"Y\"\n");
    if let Some(back) = take_back(&now, wrote, was) {
        let read = keyrx_config::parse(&back).unwrap();
        let block = read.blocks.first().unwrap();
        let z = block
            .rules()
            .iter()
            .find(|r| r.when.is_empty() && r.key.name() == Some("Z"));
        assert!(z.is_some(), "{back}");
    }
    assert_eq!(take_back("version = 1\n[[keyboard\n", wrote, was), None);
}
