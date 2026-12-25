//! Changes in the text of a file, tried with ugly files. What a file says is
//! compared here without the code that finds the changes.
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::string_slice,
    clippy::panic
)]

mod examples;
mod merge;
mod model;
mod ugly;

use keyrx_config::{apply, changes, edit, parse, write, Change, Changes, EditError};
use keyrx_engine::{Action, Keymap};
use model::{says, wished};
use proptest::prelude::*;
use ugly::Noise;

/// A file that can be read, made with `noise`.
fn readable(noise: &mut Noise) -> Option<(String, Keymap)> {
    (0..30).find_map(|_| {
        let text = noise.file();
        let keymap = parse(&text).ok()?;
        Some((text, keymap))
    })
}

fn config() -> ProptestConfig {
    let cases = std::env::var("KEYRX_CASES").ok();
    ProptestConfig {
        cases: cases.and_then(|n| n.parse().ok()).unwrap_or(2000),
        failure_persistence: None,
        max_shrink_iters: 20_000,
        max_global_rejects: 1_000_000,
        ..ProptestConfig::default()
    }
}

/// The names of the comments of `ugly` in `text`, sorted.
fn comments(text: &str) -> Vec<String> {
    let mut found: Vec<String> = text
        .split("#c")
        .skip(1)
        .map(|rest| rest.split('.').next().unwrap().to_owned())
        .collect();
    found.sort();
    found
}

/// Every line of `old` that is not about something in `list` is in `new`, in the
/// same order.
fn others_stay(old: &str, new: &str, read: &Keymap, list: &Changes) -> Result<(), TestCaseError> {
    let whole = |c: &Change| matches!(c, Change::Keyboard { .. });
    if list.list.iter().any(whole) {
        return Ok(()); // Whole pieces come, go and move.
    }
    let mut concerned = vec![false; old.lines().count() + 2];
    let lines: Vec<&str> = old.split_inclusive('\n').collect();
    let starts = model::starts(read);
    let moves = |c: &Change| matches!(c, Change::Rule { was: Some(w), now: Some(n), .. } if w.before != n.before);
    if list.list.iter().any(moves) {
        return Ok(()); // Which of two changes places is not said here.
    }
    for change in &list.list {
        for line in model::lines_of(read, &list.layers, change) {
            // A value can go on in the next lines, up to the next rule.
            let after = starts.iter().find(|&&s| s > line);
            let end = after.map_or(lines.len() + 1, |&s| s);
            concerned[line..end].iter_mut().for_each(|c| *c = true);
        }
    }
    let mut left = new.split_inclusive('\n');
    for (n, line) in lines.iter().enumerate() {
        let text = line.trim();
        // In braces something can come behind an entry in its line.
        let braces =
            line.starts_with("    ") || text.starts_with(['}', ']']) || text.contains("keys");
        let entry = text.contains('=') && !braces;
        if !concerned[n + 1] && entry && starts.contains(&(n + 1)) {
            // Only at the end of the file a line end can come.
            let same = |l: &str| l == *line || l.trim_end_matches(['\r', '\n']) == *line;
            prop_assert!(left.any(same), "line {} is gone: {line}", n + 1);
        }
    }
    Ok(())
}

fn switches(action: &Action) -> bool {
    use keyrx_engine::Hold;
    matches!(action, Action::Layer(_) | Action::Toggle(_))
        || matches!(
            action,
            Action::TapHold {
                hold: Hold::Layer(_),
                ..
            }
        )
}

/// Of one change only the bytes of its entry are others: what is in front of
/// it and what is behind it is the same.
fn one_place(old: &str, new: &str, read: &Keymap, list: &Changes) -> Result<(), TestCaseError> {
    let [change @ Change::Rule { at, was, now }] = &list.list[..] else {
        return Ok(());
    };
    let front = old.bytes().zip(new.bytes()).take_while(|(a, b)| a == b);
    let front = front.count();
    let most = old.len().min(new.len()) - front;
    let behind = old.bytes().rev().zip(new.bytes().rev());
    let behind = behind.take(most).take_while(|(a, b)| a == b).count();
    let gone = &old.as_bytes()[front..old.len() - behind];
    match (was, now) {
        (None, Some(_)) => {
            let mut rules = read.blocks.iter().filter(|b| b.pattern == at.keyboard);
            let more = rules.any(|b| model::has_keys(b, &at.keys));
            prop_assert!(more || gone.is_empty(), "more than a new rule");
        }
        // Without its last switch a layer's section goes, too.
        (Some(was), Some(now)) if was.before == now.before && !switches(&was.action) => {
            let line = model::lines_of(read, &list.layers, change)[0];
            let next = model::starts(read).into_iter().find(|&s| s > line);
            let first: usize = old.split_inclusive('\n').take(line - 1).map(str::len).sum();
            // The next one can begin in the line where this one ends.
            let shared = |n: usize| {
                let line = old.lines().nth(n - 1).unwrap();
                line.trim_start().starts_with(['}', ']', '"', '\''])
            };
            let last = next.map_or(old.len(), |n| {
                let n = if shared(n) { n + 1 } else { n };
                old.split_inclusive('\n').take(n - 1).map(str::len).sum()
            });
            prop_assert!(front >= first, "changed in front of the rule");
            prop_assert!(old.len() - behind <= last, "changed behind the rule");
        }
        _ => {}
    }
    Ok(())
}

/// `edit`, with everything that must be true of its answer.
fn edited(text: &str, list: &Changes) -> Result<Option<String>, TestCaseError> {
    let read = parse(text).unwrap();
    let goal = apply(list, &read).unwrap();
    let good = write(&goal).ok().and_then(|t| parse(&t).ok()).is_some();
    let done = match edit(text, list) {
        Ok(done) => done,
        Err(EditError::WouldNotRead(_) | EditError::CannotSay(_)) if !good => return Ok(None),
        Err(error) => {
            return Err(TestCaseError::fail(format!("{error:?}\n{text}\n{list:#?}")));
        }
    };
    let again = parse(&done.text);
    prop_assert!(again.is_ok(), "{again:?}\n{text}\n---\n{}", done.text);
    let same = says(&again.unwrap()) == says(&goal);
    prop_assert!(same, "says something else\n{text}\n---\n{}", done.text);
    let whole = |c: &Change| matches!(c, Change::Keyboard { .. });
    for gone in &done.removed {
        // With an empty line below it a comment belongs to nothing.
        let mut lines = text.lines().skip(gone.line as usize - 1);
        let own = lines.next().unwrap();
        let own = own.trim_start().starts_with('#') && !own.starts_with("    ");
        let alone = own && lines.next().is_none_or(|l| l.trim().is_empty());
        let whole = list.list.iter().any(whole);
        prop_assert!(
            !alone || whole,
            "{gone:?} stood alone\n{text}\n---\n{}",
            done.text
        );
    }
    let mut there = comments(&done.text);
    for gone in &done.removed {
        prop_assert!(text
            .lines()
            .nth(gone.line as usize - 1)
            .unwrap()
            .contains(&gone.text));
        there.extend(comments(&gone.text));
    }
    there.sort();
    prop_assert_eq!(comments(text), there, "\n{}\n---\n{}", text, done.text);
    if text.contains("\r\n") {
        prop_assert!(!done.text.replace("\r\n", "").contains('\n'), "line ends");
    } else {
        prop_assert!(!done.text.contains('\r'), "line ends");
    }
    let bom = |t: &str| t.starts_with('\u{feff}');
    prop_assert_eq!(bom(text), bom(&done.text));
    others_stay(text, &done.text, &read, list)
        .and_then(|()| one_place(text, &done.text, &read, list))
        .map_err(|e| TestCaseError::fail(format!("{e}\n{text}\n---\n{}", done.text)))?;
    Ok(Some(done.text))
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn a_file_says_what_was_asked_and_keeps_the_rest(mut noise in ugly::noise(), mut wish in ugly::noise()) {
        let Some((text, read)) = readable(&mut noise) else { return Ok(()) };
        let goal = wished(&read, &mut wish);
        let list = changes(&read, &goal);
        prop_assert_eq!(says(&apply(&list, &read).unwrap()), says(&goal));
        let nothing = edit(&text, &Changes::default()).unwrap();
        prop_assert_eq!(&nothing.text, &text);
        prop_assert!(nothing.removed.is_empty());
        for change in &list.list {
            let one = Changes { list: vec![change.clone()], layers: list.layers.clone() };
            if apply(&one, &read).is_ok() {
                edited(&text, &one)?;
            }
        }
        let Some(new) = edited(&text, &list)? else { return Ok(()) };
        let Some(back) = edited(&new, &list.inverse())? else {
            return Err(TestCaseError::fail("no way back"));
        };
        let same = says(&parse(&back).unwrap()) == says(&read);
        prop_assert!(same, "undone is something else {list:#?}\n{text}\n---\n{back}");
    }

    /// To a file that has nothing to do with it.
    #[test]
    fn a_file_becomes_any_other(mut noise in ugly::noise(), mut other in ugly::noise()) {
        let (Some((text, read)), Some((_, goal))) = (readable(&mut noise), readable(&mut other)) else {
            return Ok(());
        };
        let list = changes(&read, &goal);
        let new = edited(&text, &list)?;
        prop_assert!(new.is_some());
        prop_assert_eq!(says(&parse(&new.unwrap()).unwrap()), says(&goal));
        let back = apply(&list.inverse(), &apply(&list, &read).unwrap()).unwrap();
        prop_assert_eq!(says(&back), says(&read));
        prop_assert!(changes(&read, &read).list.is_empty());
    }
}
