//! What becomes of a file written by hand, one example for each rule.

use keyrx_config::{apply, changes, edit, parse, rebase, Changes, EditError, Edited, There};

const FILE: &str = r##"# My keys.
version = 1

[[keyboard]]
match = "*"          # all of them
chord_within = 60    # my thumbs are slow

[keyboard.keys]
# --- big ones ---

# Esc is far away
CapsLock = 'Escape'  # vim
Space = { tap = "Space", hold_layer = "nav", after = 180 } # not less!

# --- letters ---

J = "Down"

# arrows
[[keyboard.when]]
layer = "nav"        # with Space
[keyboard.when.keys]
H = "Left"
# up is K
K = "Up"

# The end.
"##;

/// The changes from what `text` says to what it says with `new` for `old`.
fn wish(text: &str, old: &str, new: &str) -> Changes {
    assert!(text.contains(old), "{old}");
    let goal = parse(&text.replace(old, new)).unwrap();
    changes(&parse(text).unwrap(), &goal)
}

/// Asks for what `old` → `new` means, and gets the file with `then` for `at`.
fn becomes(text: &str, (old, new): (&str, &str), (at, then): (&str, &str)) -> Edited {
    let done = edit(text, &wish(text, old, new)).unwrap();
    assert_eq!(text.matches(at).count(), 1, "{at}");
    assert_eq!(done.text, text.replace(at, then));
    done
}

fn gone(done: &Edited) -> Vec<(u32, &str)> {
    let gone = done.removed.iter();
    gone.map(|r| (r.line, r.text.as_str())).collect()
}

#[test]
fn a_value_changes_and_its_line_keeps_the_rest() {
    let done = becomes(FILE, ("after = 180", "after = 150"), ("180", "150"));
    assert!(done.removed.is_empty());
    becomes(FILE, ("= 60 ", "= 70 "), ("= 60 ", "= 70 "));
    // In the quotes of the file.
    becomes(FILE, ("'Escape'", "\"Tab\""), ("'Escape'", "'Tab'"));
    // An option that was not said comes behind the others.
    let pause = ("after = 180", "after = 180, pause = 90");
    becomes(FILE, pause, pause);
}

#[test]
fn a_comment_goes_with_what_it_belongs_to_and_is_told() {
    let line = "CapsLock = 'Escape'  # vim\n";
    let with = format!("# Esc is far away\n{line}");
    let done = becomes(FILE, (line, ""), (&with, ""));
    assert_eq!(gone(&done), [(11, "# Esc is far away"), (12, "# vim")]);
    assert_eq!(done.removed[0].keyboard, "*");
    assert!(done.removed[0].rule.is_some());
    // An empty line between: it stands for itself.
    let done = becomes(FILE, ("J = \"Down\"\n", ""), ("J = \"Down\"\n", ""));
    assert!(done.removed.is_empty());
}

#[test]
fn the_last_rule_takes_its_conditions_along() {
    let rules = "H = \"Left\"\n# up is K\nK = \"Up\"\n";
    let from = FILE.find("# arrows").unwrap();
    let to = FILE.find("\n# The end.").unwrap();
    // The empty line above goes, too, and the one below stays.
    let done = becomes(FILE, (rules, ""), (&FILE[from - 1..to], ""));
    let told: Vec<&str> = gone(&done).iter().map(|g| g.1).collect();
    assert_eq!(told, ["# arrows", "# with Space", "# up is K"]);
}

#[test]
fn a_new_rule_comes_behind_those_of_its_kind() {
    let new = ("J = \"Down\"\n", "J = \"Down\"\nL = \"Right\"\n");
    becomes(FILE, new, new);
    let new = ("K = \"Up\"\n", "K = \"Up\"\nL = \"Right\"\n");
    becomes(FILE, new, new);
    let more = "[[keyboard.when]]\nlanguage = \"ja\"\n[keyboard.when.keys]\nJ = \"K\"\n";
    let new = format!("K = \"Up\"\n\n{more}");
    let new = ("K = \"Up\"\n", new.as_str());
    becomes(FILE, new, new);
}

#[test]
fn a_keyboard_comes_and_goes() {
    let new = "[[keyboard]]\nmatch = \"*pad*\"\n[keyboard.keys]\nA = \"B\"\n\n";
    let with = FILE.replace("[[keyboard]]\n", &format!("{new}[[keyboard]]\n"));
    let list = changes(&parse(FILE).unwrap(), &parse(&with).unwrap());
    let there = edit(FILE, &list).unwrap();
    // All of the old file is there in one or two parts.
    let at = there.text.find("[[keyboard]]\nmatch = \"*pad*\"").unwrap();
    assert_eq!(FILE[..at], there.text[..at]);
    assert!(there.text.ends_with(&FILE[at..]), "{}", there.text);
    let back = edit(&there.text, &list.inverse()).unwrap();
    assert_eq!(back.text.trim_end(), FILE.trim_end());
    assert!(back.removed.is_empty());
}

#[test]
fn line_ends_and_the_mark_at_the_begin_stay() {
    let dos = format!("\u{feff}{}", FILE.replace('\n', "\r\n"));
    let (line, two) = ("J = \"Down\"\r\n", "J = \"Down\"\r\nL = \"Right\"\r\n");
    becomes(&dos, (line, two), (line, two));
    // Without an end of the last line.
    let short = "version = 1\n[[keyboard]]\nmatch = \"*\"\n[keyboard.keys]\nA = \"B\" # b";
    let done = edit(short, &wish(short, "A =", "C = \"D\"\nA =")).unwrap();
    assert_eq!(done.text.trim_end(), format!("{short}\nC = \"D\""));
}

#[test]
fn nothing_to_do_is_the_same_file() {
    let done = edit(FILE, &Changes::default()).unwrap();
    assert_eq!((done.text.as_str(), done.removed.len()), (FILE, 0));
}

#[test]
fn what_cannot_be_done_changes_nothing_and_says_why() {
    let list = wish(FILE, "after = 180", "after = 150");
    // Somebody was here before.
    let other = FILE.replace("180", "200");
    let Err(EditError::Unfit(unfit)) = edit(&other, &list) else {
        panic!("made over the change of somebody else");
    };
    assert!(matches!(unfit.there, There::Rule(Some(_))));
    let broken = FILE.replace("version = 1", "version = ");
    assert!(matches!(edit(&broken, &list), Err(EditError::NotRead(_))));
    // Then no key switches on the layer of the rules for H and K.
    let more = FILE.replace("J = \"Down\"", "J = { toggle = \"nav\" }");
    let list = wish(&more, "hold_layer = \"nav\"", "hold = \"LCtrl\"");
    let error = edit(FILE, &list).unwrap_err();
    assert!(matches!(error, EditError::WouldNotRead(_)), "{error}");
}

/// The walk of the owner's review: a rule written in an editor while the window
/// has a draft.
#[test]
fn a_rule_written_elsewhere_survives_the_draft_of_the_window() {
    let draft = wish(FILE, "\"Down\"", "\"PageDown\"");
    let elsewhere = FILE.replace("# arrows", "# mine!\nF1 = \"F2\"\n\n# arrows");
    let fitted = rebase(&draft, &parse(&elsewhere).unwrap());
    assert!(fitted.conflicts.is_empty());
    let done = edit(&elsewhere, &fitted.applies).unwrap();
    assert_eq!(done.text, elsewhere.replace("\"Down\"", "\"PageDown\""));
}

#[test]
fn both_sides_changed_the_same() {
    let draft = wish(FILE, "after = 180", "after = 150, pause = 90");
    let theirs = parse(&FILE.replace("after = 180", "after = 200")).unwrap();
    let fitted = rebase(&draft, &theirs);
    assert_eq!(fitted.conflicts[0].options, ["after"]);
    let mut mine = fitted.applies.clone();
    mine.list.extend(fitted.conflicts[0].mine.clone());
    let said = parse(&FILE.replace("after = 180", "after = 150, pause = 90")).unwrap();
    let now = apply(&mine, &theirs).unwrap();
    assert!(changes(&now, &said).list.is_empty());
    // Another option of the same key is no conflict.
    let theirs = parse(&FILE.replace("tap = \"Space\"", "tap = \"Enter\"")).unwrap();
    assert!(rebase(&draft, &theirs).conflicts.is_empty());
}

/// The largest file that can be read: every rule of a key in another layer.
#[test]
fn a_file_at_the_limit_is_changed_in_place() {
    let mut text = "version = 1\n[[keyboard]]\nmatch = \"*\"\n[keyboard.keys]\n".to_owned();
    let keys = ["A", "B", "C", "D", "E", "F", "G", "H", "I"];
    text += "Space = { toggle = \"l0\" }\n";
    for layer in 0..900 {
        text += &format!("[[keyboard.when]]\nlayer = \"l{layer}\"\n[keyboard.when.keys]\n");
        let next = (layer + 1) % 900;
        text += &format!("Z = {{ toggle = \"l{next}\" }}\n");
        for key in keys {
            text += &format!("{key} = \"X\" # {layer}\n");
        }
    }
    let list = wish(&text, "A = \"X\" # 450\n", "A = \"Y\" # 450\n");
    assert_eq!(list.list.len(), 1);
    let start = std::time::Instant::now();
    let done = edit(&text, &list).unwrap();
    println!("one change: {:?}", start.elapsed());
    let start = std::time::Instant::now();
    parse(&text).unwrap();
    println!("reading it once: {:?}", start.elapsed());
    let with = text.replace("A = \"X\" # 450\n", "A = \"Y\" # 450\n");
    assert!(done.text == with);
}

/// Two keyboards with the same keys and layers, one behind the other without
/// anything that ends the first; and a rule for two layers beside one for a
/// single layer. (Finding 5 of the outside look at the old engine.)
#[test]
fn a_change_meets_only_its_own_keyboard_and_layer() {
    let part = |name: &str| {
        format!(
            "[[keyboard]]\nmatch = \"{name}\"\n[keyboard.keys]\nA = \"B\"\n\
             F1 = {{ layer = \"one\" }}\nF2 = {{ layer = \"two\" }}\n\
             [[keyboard.when]]\nlayer = [\"one\", \"two\"]\n[keyboard.when.keys]\nH = \"Up\"\n\
             [[keyboard.when]]\nlayer = \"one\"\n[keyboard.when.keys]\nH = \"Left\"\n"
        )
    };
    let (left, right) = (part("left"), part("right"));
    let file = format!("version = 1\n{left}{right}");
    for (old, new) in [
        ("A = \"B\"", "A = \"C\""),
        ("\"Up\"", "\"Down\""),
        ("\"Left\"", "\"Home\""),
    ] {
        for (l, r) in [
            (left.replace(old, new), right.clone()),
            (left.clone(), right.replace(old, new)),
        ] {
            let wanted = format!("version = 1\n{l}{r}");
            let list = changes(&parse(&file).unwrap(), &parse(&wanted).unwrap());
            assert_eq!(edit(&file, &list).unwrap().text, wanted);
        }
    }
}
