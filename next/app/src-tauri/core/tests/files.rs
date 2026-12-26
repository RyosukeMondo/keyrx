//! The profile folder: what is written, what is put back, what is never
//! touched.
#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::PathBuf;

use keyrx_app_core::Files;
use tempfile::TempDir;

struct Place {
    dir: TempDir,
}

impl Place {
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        fs::create_dir(dir.path().join("p")).unwrap();
        fs::write(dir.path().join("p/work.toml"), "old").unwrap();
        fs::write(dir.path().join("p/vim.rhai"), "script").unwrap();
        Self { dir }
    }
    fn files(&self) -> Files {
        Files::new(self.dir.path().join("p"), &self.dir.path().join("s"))
    }
    fn at(&self, name: &str) -> PathBuf {
        self.dir.path().join("p").join(name)
    }
    fn text(&self, name: &str) -> String {
        fs::read_to_string(self.at(name)).unwrap()
    }
}

#[test]
fn a_script_is_never_written() {
    let place = Place::new();
    std::os::unix::fs::symlink(place.at("vim.rhai"), place.at("link.toml")).unwrap();
    let files = place.files();
    assert_eq!(files.read("vim").unwrap().form, "rhai");
    for name in ["vim", "vim.rhai", "link"] {
        assert!(files.begin(name, "x", "old", 1).is_err(), "{name}");
        assert!(files.create(name, "x").is_err(), "{name}");
    }
    files.give_up();
    assert_eq!(place.text("vim.rhai"), "script");
}

/// What a link in the way of a file could reach.
#[test]
fn no_link_leads_a_write_to_a_script() {
    use std::os::unix::fs::symlink;
    let place = Place::new();
    let script = place.at("vim.rhai");
    let state = place.dir.path().join("s");
    fs::create_dir(&state).unwrap();
    for name in [".work.toml.new", "work.new", ".work.toml.tmp"] {
        symlink(&script, place.at(name)).unwrap();
    }
    symlink(&script, state.join(".app-trial.json.new")).unwrap();
    symlink(&script, state.join("app-trial.json")).unwrap();
    symlink(&script, state.join("app.lock")).unwrap();
    let files = place.files();
    files.begin("work", "new", "old", 1).unwrap();
    assert_eq!(place.text("work.toml"), "new");
    assert!(!place.at("work.toml").is_symlink());
    files.ended(1, false);
    assert_eq!(place.text("work.toml"), "old");
    symlink(&script, place.at("fresh.toml")).unwrap();
    assert!(files.create("fresh", "x").is_err());
    let folders = keyrx_app_core::Folders {
        sockets: vec![place.dir.path().join("socket")],
        profiles: place.dir.path().join("p"),
        state,
    };
    assert!(folders.only_one().is_err());
    let downloads = TempDir::new().unwrap();
    symlink(&script, downloads.path().join("keyrx-recording.jsonl")).unwrap();
    keyrx_app_core::save_recording(downloads.path(), "keys", &[]).unwrap();
    assert_eq!(place.text("vim.rhai"), "script");
}

/// The profile itself turns into a link while it is on trial.
#[test]
fn a_file_that_became_a_link_is_replaced_not_followed() {
    let place = Place::new();
    let files = place.files();
    let link_to = |script: &str| {
        fs::write(place.at("vim.rhai"), script).unwrap();
        fs::remove_file(place.at("work.toml")).unwrap();
        std::os::unix::fs::symlink(place.at("vim.rhai"), place.at("work.toml")).unwrap();
    };
    // Even if the script says what was on trial.
    let begun = files.begin("work", "new", "old", 1).unwrap();
    link_to("new");
    files.refused(begun);
    assert_eq!(place.text("vim.rhai"), "new");
    assert_eq!(place.text("work.toml"), "old");
    // One that says something else is somebody's own, and stays.
    let begun = files.begin("work", "new", "old", 2).unwrap();
    link_to("script");
    files.refused(begun);
    assert_eq!(place.text("vim.rhai"), "script");
    assert!(place.at("work.toml").is_symlink());
}

/// Links to settings files are for people who keep them elsewhere.
#[test]
fn a_link_to_a_settings_file_stays_a_link() {
    let place = Place::new();
    let real = place.dir.path().join("dotfiles.toml");
    fs::write(&real, "old").unwrap();
    std::os::unix::fs::symlink(&real, place.at("linked.toml")).unwrap();
    let files = place.files();
    files.begin("linked", "new", "old", 1).unwrap();
    assert!(place.at("linked.toml").is_symlink());
    assert_eq!(fs::read_to_string(&real).unwrap(), "new");
}

#[test]
fn a_memory_that_names_a_script_changes_nothing() {
    let place = Place::new();
    let state = place.dir.path().join("s");
    fs::create_dir(&state).unwrap();
    let trial = format!(
        r#"{{"path": {:?}, "old": "x", "new": "script"}}"#,
        place.at("vim.rhai")
    );
    fs::write(state.join("app-trial.json"), trial).unwrap();
    place.files();
    assert_eq!(place.text("vim.rhai"), "script");
}

#[test]
fn a_write_leaves_no_other_file_and_keeps_the_rights() {
    use std::os::unix::fs::PermissionsExt;
    let place = Place::new();
    let mode = |m: u32| fs::Permissions::from_mode(m);
    fs::set_permissions(place.at("work.toml"), mode(0o640)).unwrap();
    let files = place.files();
    let begun = files.begin("work", "new", "old", 1).unwrap();
    let rights = fs::metadata(place.at("work.toml")).unwrap().permissions();
    assert_eq!(rights.mode() & 0o777, 0o640);
    assert_eq!(fs::read_dir(place.dir.path().join("p")).unwrap().count(), 2);
    // It cannot be put in place: the new file goes again.
    fs::remove_file(place.at("work.toml")).unwrap();
    fs::create_dir(place.at("work.toml")).unwrap();
    files.refused(begun);
    assert_eq!(fs::read_dir(place.dir.path().join("p")).unwrap().count(), 2);
}

#[test]
fn nothing_outside_the_folder_is_read_or_written() {
    let place = Place::new();
    fs::write(place.dir.path().join("outside.toml"), "secret").unwrap();
    let files = place.files();
    let outside = place.dir.path().join("outside").display().to_string();
    for name in ["../outside", outside.as_str(), "", ".", "a/b", ".x", "a\0b"] {
        assert!(files.read(name).is_err(), "{name}");
        assert!(files.path(name).is_err(), "{name}");
        assert!(files.begin(name, "x", "old", 1).is_err(), "{name}");
        assert!(files.create(name, "x").is_err(), "{name}");
    }
    files.create("旅 行-2", "new").unwrap();
    assert_eq!(place.text("旅 行-2.toml"), "new");
    assert!(files.create("work", "x").is_err());
    assert_eq!(place.text("work.toml"), "old");
}

#[test]
fn a_trial_ends_with_the_old_or_the_new_text() {
    let place = Place::new();
    let files = place.files();
    files.begin("work", "new", "old", 1).unwrap();
    assert_eq!(place.text("work.toml"), "new");
    files.ended(9, true);
    files.ended(1, false);
    assert_eq!(place.text("work.toml"), "old");
    files.begin("work", "new", "old", 2).unwrap();
    files.ended(2, true);
    files.give_up();
    assert_eq!(place.text("work.toml"), "new");
}

/// Somebody saved the file after the window had read it.
#[test]
fn what_was_saved_elsewhere_is_never_written_over() {
    let place = Place::new();
    let files = place.files();
    fs::write(place.at("work.toml"), "by hand").unwrap();
    let refused = |was, id| files.begin("work", "new", was, id).err().unwrap().kind;
    assert_eq!(refused("old", 1), "changed");
    assert_eq!(place.text("work.toml"), "by hand");
    files.begin("work", "new", "by hand", 1).unwrap();
    // In a trial, too; and its end leaves alone what is not its own.
    fs::write(place.at("work.toml"), "later").unwrap();
    assert_eq!(refused("by hand", 2), "changed");
    files.ended(1, false);
    assert_eq!(place.text("work.toml"), "later");
    // A refusal ends no trial.
    files.begin("work", "new", "later", 3).unwrap();
    assert_eq!(refused("other", 4), "changed");
    files.ended(3, false);
    assert_eq!(place.text("work.toml"), "later");
}

/// Saved while the service was asked, which then refused.
#[test]
fn a_refusal_leaves_alone_what_was_saved_meanwhile() {
    let place = Place::new();
    let files = place.files();
    let begun = files.begin("work", "new", "old", 1).unwrap();
    fs::write(place.at("work.toml"), "by hand").unwrap();
    files.refused(begun);
    files.give_up();
    assert_eq!(place.text("work.toml"), "by hand");
    // And it is news for the window.
    files.begin("work", "new", "by hand", 2).unwrap();
    files.ended(2, false);
    assert_eq!(place.text("work.toml"), "by hand");
}

#[test]
fn a_second_trial_goes_back_to_before_the_first() {
    let place = Place::new();
    let files = place.files();
    files.begin("work", "one", "old", 1).unwrap();
    let second = files.begin("work", "two", "old", 2).unwrap();
    files.ended(1, false);
    assert_eq!(place.text("work.toml"), "two");
    // Refused: the first one is still on trial.
    files.refused(second);
    assert_eq!(place.text("work.toml"), "one");
    files.ended(1, false);
    assert_eq!(place.text("work.toml"), "old");
}

#[test]
fn a_window_that_died_leaves_nothing_behind() {
    let place = Place::new();
    let files = place.files();
    files.begin("work", "new", "old", 1).unwrap();
    drop(files);
    assert_eq!(place.text("work.toml"), "new");
    place.files();
    assert_eq!(place.text("work.toml"), "old");
    // And what was saved elsewhere meanwhile is not lost.
    let files = place.files();
    files.begin("work", "new", "old", 1).unwrap();
    fs::write(place.at("work.toml"), "by hand").unwrap();
    files.ended(1, false);
    assert_eq!(place.text("work.toml"), "by hand");
}

#[test]
fn only_what_others_save_is_news() {
    let place = Place::new();
    let files = place.files();
    assert!(files.changed().is_empty());
    files.begin("work", "longer text", "old", 1).unwrap();
    files.create("fresh", "x").unwrap();
    assert!(files.changed().is_empty());
    files.ended(1, false);
    assert!(files.changed().is_empty());
    fs::write(place.at("vim.rhai"), "another script").unwrap();
    assert_eq!(files.changed(), ["vim"]);
    assert!(files.changed().is_empty());
    // Also if nobody looked before the trial ended.
    files.begin("work", "on trial", "old", 2).unwrap();
    fs::write(place.at("work.toml"), "saved by hand").unwrap();
    files.ended(2, false);
    assert_eq!(files.changed(), ["work"]);
}

#[test]
fn a_recording_is_a_new_file_for_this_user_only() {
    use std::os::unix::fs::PermissionsExt;
    let dir = TempDir::new().unwrap();
    let first = keyrx_app_core::save_recording(dir.path(), "a", &[]).unwrap();
    let second = keyrx_app_core::save_recording(dir.path(), "b", &[]).unwrap();
    assert_ne!(first, second);
    assert_eq!(fs::read_to_string(&first).unwrap(), "a");
    assert_eq!(
        fs::metadata(&first).unwrap().permissions().mode() & 0o777,
        0o600
    );
}

/// A recording is tried with one set of rules, so each has a file.
#[test]
fn what_was_typed_under_other_rules_goes_to_files_beside_it() {
    let dir = TempDir::new().unwrap();
    // In the way of the second one only: then neither is left behind.
    fs::write(dir.path().join("keyrx-recording.before-2.jsonl"), "mine").unwrap();
    let before = ["old".to_owned(), "newer".to_owned()];
    let at = keyrx_app_core::save_recording(dir.path(), "now", &before).unwrap();
    assert_eq!(at, dir.path().join("keyrx-recording-2.jsonl"));
    let mut all: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .map(|f| f.unwrap().path())
        .map(|p| {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            (name, fs::read_to_string(p).unwrap())
        })
        .collect();
    all.sort();
    let all: Vec<_> = all.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    let expected = [
        ("keyrx-recording-2.before-1.jsonl", "old"),
        ("keyrx-recording-2.before-2.jsonl", "newer"),
        ("keyrx-recording-2.jsonl", "now"),
        ("keyrx-recording.before-2.jsonl", "mine"),
    ];
    assert_eq!(all, expected);
}

const BEFORE: &str = "version = 1\n[[keyboard]]\n[keyboard.keys]\n# why A\nA = \"B\"\nC = \"D\"\n";

/// Saved during a trial: the end of the trial takes out only what it put in.
#[test]
fn a_trial_is_taken_out_of_a_file_that_was_saved_meanwhile() {
    let place = Place::new();
    let tried = BEFORE.replace("# why A\nA = \"B\"\n", "");
    let theirs = format!("{tried}H = \"I\"\n");
    let both = format!("{BEFORE}H = \"I\"\n");
    // By the end of the trial, by a refusal, and by the next window.
    for how in 0..3 {
        fs::write(place.at("work.toml"), BEFORE).unwrap();
        let files = place.files();
        assert!(files.changed().is_empty() || how > 0);
        let begun = files.begin("work", &tried, BEFORE, 1).unwrap();
        fs::write(place.at("work.toml"), &theirs).unwrap();
        match how {
            0 => files.ended(1, false),
            1 => files.refused(begun),
            _ => {
                drop(files);
                place.files();
            }
        }
        assert_eq!(place.text("work.toml"), both, "{how}");
    }
}
