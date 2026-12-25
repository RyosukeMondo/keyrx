//! Files with a slip in them, and files made to hurt: always an answer, never
//! a panic. In a web page a panic would end the engine.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::string_slice)]

use std::fmt::Write as _;
use std::ops::Range;
use std::time::{Duration, Instant};

use keyrx_config::{notes, parse, write, Problem, MOST_LAYERS, MOST_RULES};
use proptest::prelude::*;

const HEAD: &str = "version = 1\n[[keyboard]]\n[keyboard.keys]\n";

/// Everything a file can say.
const ALL: &str = r#"# mine
version = 1

[[keyboard]]
match = "*num*"
[keyboard.keys]
Numpad0 = 'Space' # literal

[[keyboard]]
match = "*"
chord_within = 60
[keyboard.hands]
left = ["Num6", "Y"]
[keyboard.keys]
CapsLock = "Escape"
Space = { tap = "Space", hold_layer = "nav" }
S = { tap = "S", hold = "LAlt", typing = "other_hand", pause = 150 }
F1 = "LCtrl+LShift+T"
F2 = { type = ["H", "I"] }
F3 = { toggle = "game" }
RShift = { once = "RShift", within = 900, after = 300 }
"J+K" = "Escape"
[[keyboard.when]]
layer = ["nav", "!game"]
language = "ja"
app = ["firefox*", "!*private*"]
[keyboard.when.keys]
H = "Left"
[[keyboard.when]]
ime = true
device = "*usb*"
[keyboard.when.keys]
H = "Right"
"#;

fn first(text: &str) -> String {
    parse(text).unwrap_err().first().unwrap().to_string()
}

#[test]
fn a_missing_comma_is_said_with_its_line() {
    for (keys, line) in [
        ("Space = { tap = \"Space\" hold = }", 4),
        ("Space = { tap = \"Space\" hold = \"LCtrl\" }", 4),
        ("A = \"B\"\nSpace = { tap = \"Space\" ] hold = }", 5),
        ("A = \"B\"\n\nSpace = { tap = \"Space\"\nhold = }", 6),
        ("Space = { tap = \"Space\" hold = , after = 1 }", 4),
        ("A = \"B\"\nC = \"D\nE = \"F\"", 5),
        ("A = \"B\"\nC =\nE = \"F\"", 5),
        ("A = \"B\"\nC = \"\"\"D\nE = \"F\"\nG = \"H\"", 5),
        ("A = \"B\"\nC = \'\'\'D\nE = \"F\"", 5),
        ("A = \"B\"\nC = \"\"\"\nD\\\"\"\"\nE = \"F\"", 5),
        ("A = \"\"\"B\nC\\q\"\"\"\nD = \"E\"", 5),
    ] {
        let text = format!("{HEAD}{keys}\n");
        let said = first(&text);
        assert!(
            said.starts_with(&format!("line {line}: ")),
            "{keys}: {said}"
        );
        assert_eq!(parse(&text).unwrap_err().len(), 1, "{keys}");
    }
}

/// Words, texts in quotes, numbers, spaces and single signs.
fn tokens(text: &str) -> Vec<Range<usize>> {
    let kind = |c: char| match c {
        c if c.is_alphanumeric() || c == '_' => 1,
        ' ' => 2,
        _ => 0,
    };
    let mut all: Vec<Range<usize>> = Vec::new();
    let mut before = 0;
    for (at, c) in text.char_indices() {
        let end = at + c.len_utf8();
        match all.last_mut() {
            Some(last) if kind(c) != 0 && kind(c) == before => last.end = end,
            _ => all.push(at..end),
        }
        before = kind(c);
    }
    all
}

/// Whatever `text` is, there is an answer that makes sense.
fn answers(text: &str) {
    let lines = u32::try_from(text.split('\n').count()).unwrap();
    match parse(text) {
        Ok(keymap) => {
            let known = |note: &Problem| note.line <= lines;
            assert!(notes(&keymap).iter().all(known), "{text}");
            let again = write(&keymap).unwrap();
            assert!(parse(&again).is_ok(), "{text}\nwritten as\n{again}");
        }
        Err(problems) => {
            assert!(!problems.is_empty(), "{text}");
            for problem in problems {
                assert!(problem.line <= lines, "{problem}\n{text}");
                assert!(!problem.message.is_empty(), "{text}");
            }
        }
    }
}

#[test]
fn a_file_cut_off_anywhere_gets_an_answer() {
    for (at, _) in ALL.char_indices() {
        answers(&ALL[..at]);
        answers(&ALL[at..]);
    }
}

#[test]
fn a_slip_of_one_or_two_tokens_gets_an_answer() {
    let tokens = tokens(ALL);
    let text = |range: &Range<usize>| &ALL[range.clone()];
    let signs = [
        "=", ",", "\"", "'", "{", "}", "[", "]", ".", "#", "\n", "x", "\\", "\r", "\0",
    ];
    for (at, token) in tokens.iter().enumerate() {
        let (before, after) = (&ALL[..token.start], &ALL[token.end..]);
        for sign in signs {
            answers(&format!("{before}{sign}{}{after}", text(token)));
            answers(&format!("{before}{sign}{after}"));
        }
        answers(&format!("{before}{0}{0}{after}", text(token)));
        // Removed: this one, and up to twelve more.
        for last in tokens.iter().skip(at).take(13) {
            answers(&format!("{before}{}", &ALL[last.end..]));
        }
        for other in tokens.iter().skip(at + 1).take(12) {
            let between = &ALL[token.end..other.start];
            let rest = &ALL[other.end..];
            answers(&format!(
                "{before}{}{between}{}{rest}",
                text(other),
                text(token)
            ));
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 20_000, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn many_slips_get_an_answer(
        slips in prop::collection::vec((0u8..4, any::<prop::sample::Index>(), any::<prop::sample::Index>()), 1..8)
    ) {
        let mut parts: Vec<&str> = tokens(ALL).into_iter().map(|r| &ALL[r]).collect();
        for (kind, a, b) in slips {
            let (a, b) = (a.index(parts.len()), b.index(parts.len()));
            match kind {
                0 => drop(parts.remove(a)),
                1 => parts.insert(b, parts[a]),
                2 => parts.swap(a, b),
                _ => drop(parts.drain(a.min(b)..(a.min(b) + 5).min(a.max(b)))),
            }
        }
        answers(&parts.concat());
    }
}

/// `text` is answered with `says`, soon.
fn refused(what: &str, text: &str, says: &str) {
    let start = Instant::now();
    let said = first(text);
    let took = start.elapsed();
    println!("{what}: {} bytes in {took:?}", text.len());
    assert!(said.contains(says), "{what}: {said}");
    assert!(took < Duration::from_secs(5), "{what} took {took:?}");
}

#[test]
fn a_file_that_says_too_much_is_refused_soon() {
    let when = |n: usize, layer: &dyn Fn(usize) -> String| {
        let mut text = HEAD.to_owned();
        for i in 0..n {
            let layer = layer(i);
            let _ = write!(
                text,
                "[[keyboard.when]]\nlayer = \"{layer}\"\n[keyboard.when.keys]\nA = \"B\"\n"
            );
        }
        text
    };
    let line = 4 + 4 * MOST_LAYERS + 1;
    let layers = format!("line {line}: a file has at most {MOST_LAYERS} layers");
    refused("layers", &when(70_000, &|i| format!("!l{i}")), &layers);
    let line = 4 + 4 * (MOST_RULES / 2);
    let rules = format!("line {line}: a file has at most {MOST_RULES} rules");
    refused("conditions", &when(70_000, &|_| "!l".into()), &rules);
    let names = vec!["\"a\""; 70_000].join(", ");
    let list = format!("{HEAD}[[keyboard.when]]\nlayer = [{names}]\n[keyboard.when.keys]\n");
    refused("names", &list, "line 5: \"layer\" takes at most 100 names");
    let blocks = "[[keyboard]]\nmatch = \"a\"\n".repeat(70_000);
    let blocks = format!("version = 1\n{blocks}");
    refused("keyboards", &blocks, "never used");
    let wrong = format!(
        "{HEAD}{}",
        "[[keyboard.when]]\nlayr = \"a\"\n".repeat(70_000)
    );
    refused("mistakes", &wrong, "line 4: this [[keyboard.when]] has no");
    for (what, open) in [("lists", "["), ("tables", "{a="), ("names", "a.")] {
        let deep = format!("version = 1\nx = {}", open.repeat(100_000));
        refused(what, &deep, "line 2: ");
    }
}

/// The largest file that is allowed, in the shapes that cost most.
#[test]
fn a_file_at_the_limit_is_read_soon() {
    let mut names = Vec::new();
    for (_, a) in keyrx_engine::KEY_NAMES {
        for (_, b) in keyrx_engine::KEY_NAMES.iter().filter(|(_, b)| a < b) {
            names.push(format!("\"{a}+{b}\" = \"A\"\n"));
        }
    }
    names.truncate(MOST_RULES);
    let chords = format!("{HEAD}{}", names.concat());
    let mut layers = String::from(HEAD);
    for i in 0..MOST_RULES / 2 {
        let (a, b, c) = (i % 10, i / 10 % 10, i / 100);
        let _ = write!(
            layers,
            "[[keyboard.when]]\nlayer = [\"!a{a}\", \"!b{b}\", \"!c{c}\"]\n\
             [keyboard.when.keys]\nA = \"B\"\n"
        );
    }
    for (what, text) in [("chords", chords), ("conditions", layers)] {
        let start = Instant::now();
        let keymap = parse(&text).unwrap();
        assert!(notes(&keymap).len() <= MOST_RULES);
        let again = parse(&write(&keymap).unwrap()).unwrap();
        let took = start.elapsed();
        println!("{what}: {} bytes in {took:?}", text.len());
        assert_eq!(again.blocks.len(), 1);
        assert!(took < Duration::from_secs(10), "{what} took {took:?}");
    }
}
