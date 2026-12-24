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
        assert!(files.begin(name, "x", 1).is_err(), "{name}");
        assert!(files.create(name, "x").is_err(), "{name}");
    }
    files.give_up();
    assert_eq!(place.text("vim.rhai"), "script");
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
        assert!(files.begin(name, "x", 1).is_err(), "{name}");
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
    files.begin("work", "new", 1).unwrap();
    assert_eq!(place.text("work.toml"), "new");
    files.ended(9, true);
    files.ended(1, false);
    assert_eq!(place.text("work.toml"), "old");
    files.begin("work", "new", 2).unwrap();
    files.ended(2, true);
    files.give_up();
    assert_eq!(place.text("work.toml"), "new");
}

#[test]
fn a_second_trial_goes_back_to_before_the_first() {
    let place = Place::new();
    let files = place.files();
    files.begin("work", "one", 1).unwrap();
    let second = files.begin("work", "two", 2).unwrap();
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
    files.begin("work", "new", 1).unwrap();
    drop(files);
    assert_eq!(place.text("work.toml"), "new");
    place.files();
    assert_eq!(place.text("work.toml"), "old");
    // And what was saved elsewhere meanwhile is not lost.
    let files = place.files();
    files.begin("work", "new", 1).unwrap();
    fs::write(place.at("work.toml"), "by hand").unwrap();
    files.ended(1, false);
    assert_eq!(place.text("work.toml"), "by hand");
}

#[test]
fn only_what_others_save_is_news() {
    let place = Place::new();
    let files = place.files();
    assert!(files.changed().is_empty());
    files.begin("work", "longer text", 1).unwrap();
    files.create("fresh", "x").unwrap();
    assert!(files.changed().is_empty());
    files.ended(1, false);
    assert!(files.changed().is_empty());
    fs::write(place.at("vim.rhai"), "another script").unwrap();
    assert_eq!(files.changed(), ["vim"]);
    assert!(files.changed().is_empty());
}

#[test]
fn a_recording_is_a_new_file_for_this_user_only() {
    use std::os::unix::fs::PermissionsExt;
    let dir = TempDir::new().unwrap();
    let first = keyrx_app_core::save_recording(dir.path(), "a").unwrap();
    let second = keyrx_app_core::save_recording(dir.path(), "b").unwrap();
    assert_ne!(first, second);
    assert_eq!(fs::read_to_string(&first).unwrap(), "a");
    assert_eq!(
        fs::metadata(&first).unwrap().permissions().mode() & 0o777,
        0o600
    );
}
