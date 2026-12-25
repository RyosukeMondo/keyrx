//! The command line, without any keyboard: the folders are empty, so nothing
//! could be taken even if it started.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::process::{Command, Output, Stdio};

fn keyrx(folder: &std::path::Path, words: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_keyrx"));
    command
        .args(words)
        .env("KEYRX_SOCKET", folder.join("run/socket"))
        .env("KEYRX_PROFILES", folder.join("profiles"))
        .env("KEYRX_STATE", folder.join("state"))
        .stdin(Stdio::null());
    command.output().unwrap()
}

#[test]
fn it_does_not_run_without_being_told_which_keyboards() {
    let folder = tempfile::tempdir().unwrap();
    for words in [
        vec!["run"],
        vec!["run", "--device", "x", "--all-keyboards"],
        vec!["run", "--device", ""],
    ] {
        let output = keyrx(folder.path(), &words);
        assert!(!output.status.success(), "{words:?}");
        let said = String::from_utf8(output.stderr).unwrap();
        assert!(
            said.contains("--all-keyboards") || said.contains("name"),
            "{said}"
        );
        assert!(!folder.path().join("run/socket").exists());
        assert!(!folder.path().join("state").exists(), "nothing was begun");
    }
}

#[test]
fn without_a_service_the_commands_say_so() {
    let folder = tempfile::tempdir().unwrap();
    for words in [&["status"][..], &["pause"], &["profiles", "use", "x"]] {
        let output = keyrx(folder.path(), words);
        assert!(!output.status.success());
        assert!(!output.stderr.is_empty());
    }
}

/// A folder called `dist` is ignored by git, and the files were lost once.
#[test]
fn the_files_for_the_system_are_in_the_repository() {
    let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut git = Command::new("git");
    let files = git.args(["ls-files", "system"]);
    let listed = files.current_dir(here).output().unwrap().stdout;
    let listed = String::from_utf8(listed).unwrap();
    for entry in std::fs::read_dir(here.join("system")).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        assert!(listed.contains(&name), "git does not have {name}");
    }
}
