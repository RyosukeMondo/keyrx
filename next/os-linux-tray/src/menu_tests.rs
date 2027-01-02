#![allow(clippy::panic, clippy::unwrap_used)]
use super::*;

const JAPANESE: Words = Words { japanese: true };

fn state(mode: &str, more: &str) -> State {
    let text = format!(
        r#"{{"version":"1","mode":"{mode}","profile":"daily","running":null,"trial_seconds_left":null,
        "keyboards_held":1,"layers_on":[],"recording":false,"record_seconds_left":null,
        "session":"present","crashes_in_a_row":0,"notes":["a note"]{more}}}"#
    );
    State {
        status: Some(serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}: {text}"))),
        allowed: true,
        keyboards: vec!["JIS".into()],
    }
}

fn actions(state: &State) -> Vec<Action> {
    let all = lines(state, JAPANESE).into_iter();
    all.filter_map(|line| match line {
        Line::Do(_, action) => Some(action),
        _ => None,
    })
    .collect()
}

fn with_page(rest: &[Action]) -> Vec<Action> {
    let page = cfg!(feature = "viewer").then_some(Action::Layout);
    page.into_iter().chain(rest.iter().cloned()).collect()
}

#[test]
fn each_state_has_the_actions_that_help_and_no_other() {
    use Action::{Allow, Pause, Problem, Quit, Resume, Start, Stop};
    let works = state("remapping", "");
    assert_eq!(actions(&works), with_page(&[Pause, Stop, Quit]));
    for mode in ["paused", "emergency"] {
        let rests = state(mode, "");
        assert_eq!(actions(&rests), with_page(&[Resume, Stop, Quit]), "{mode}");
    }
    let stopped = State {
        status: None,
        ..works.clone()
    };
    assert_eq!(actions(&stopped), with_page(&[Start, Quit]));
    let new = State {
        allowed: false,
        ..stopped
    };
    let expected = [vec![Allow("JIS".into())], with_page(&[Quit])].concat();
    assert_eq!(actions(&new), expected);
    let failed = r#","keyboards":[{"name":"JIS","state":"failed","problem":"taken by X"}]"#;
    let failed = state("remapping", failed);
    assert_eq!(actions(&failed).first(), Some(&Problem));
    assert!(problems(failed.status.as_ref().unwrap()).contains("JIS: taken by X"));
}

#[test]
fn a_keyboard_is_only_chosen_without_asking_if_there_is_one() {
    let new = |keyboards: &[&str]| State {
        keyboards: keyboards.iter().map(|&k| k.into()).collect(),
        ..State::default()
    };
    let several = lines(&new(&["A", "B"]), JAPANESE);
    let found = several.iter().find_map(|line| match line {
        Line::More(_, lines) => Some(lines.len()),
        _ => None,
    });
    assert_eq!(found, Some(2));
    assert!(!actions(&new(&["A", "B"])).contains(&Action::Allow("A".into())));
    assert!(!actions(&new(&[]))
        .iter()
        .any(|a| matches!(a, Action::Allow(_))));
}

#[test]
fn the_entries_keep_the_order_and_the_words_of_all_systems() {
    for japanese in [false, true] {
        let words = Words { japanese };
        for (mode, more) in [("remapping", ""), ("paused", ""), ("pass_through", "")] {
            let all = lines(&state(mode, more), words);
            let shown: Vec<_> = all
                .iter()
                .filter_map(|line| match line {
                    Line::Do(text, _) | Line::More(text, _) => Some(text.as_str()),
                    _ => None,
                })
                .collect();
            let shared = order().flat_map(|id| match id {
                "help" => vec![words.shared("permission"), words.shared("problem")],
                id => vec![words.shared(id)],
            });
            let expected: Vec<_> = shared.filter(|text| shown.contains(text)).collect();
            assert_eq!(shown, expected, "{mode}");
            assert!(!shown.contains(&"KeyRx"), "a word is missing in menu.json");
        }
    }
}
