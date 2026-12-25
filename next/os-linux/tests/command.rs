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

/// The unit, the program and the commands mean the same place.
#[test]
fn a_command_looks_where_the_unit_listens_and_names_every_place() {
    let unit = include_str!("../system/keyrx@.service");
    assert!(unit.contains("KEYRX_SOCKET=/run/keyrx-%i/control.sock "));
    assert!(unit.contains("\nRuntimeDirectory=keyrx-%i\n"));
    let name = Command::new("id").arg("-un").output().unwrap().stdout;
    let name = String::from_utf8(name).unwrap();
    let installed = format!("/run/keyrx-{}/control.sock", name.trim());
    if std::path::Path::new(&installed).exists() {
        // Somebody uses it here: leave it alone.
        return;
    }
    let run = |socket: Option<&str>| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_keyrx"));
        command.env_remove("KEYRX_SOCKET").arg("status");
        command.env("XDG_RUNTIME_DIR", "/nowhere");
        command.args(socket.map(|s| format!("--socket={s}")));
        let output = command.output().unwrap();
        assert!(!output.status.success());
        let said = [output.stdout, output.stderr].concat();
        String::from_utf8(said).unwrap()
    };
    let said = run(None);
    let (first, second) = said.split_once(", then ").unwrap();
    assert!(first.contains(&installed), "{said}");
    assert!(
        second.contains("/nowhere/keyrx-next/control.sock"),
        "{said}"
    );
    let said = run(Some("/x/s"));
    assert!(said.contains("/x/s") && !said.contains("then"), "{said}");
}
