//! The rules between the crates, checked instead of remembered.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// Which crates each crate may use, of this repository. Adding an edge here is
/// a decision about the design, so it shows up in a review.
const MAY_USE: &[(&str, &[&str])] = &[
    ("keyrx-engine", &[]),
    ("keyrx-config", &["keyrx-engine"]),
    ("keyrx-journal", &["keyrx-engine", "keyrx-config"]),
    (
        "keyrx-lab",
        &["keyrx-engine", "keyrx-config", "keyrx-journal"],
    ),
    (
        "keyrx-web",
        &["keyrx-engine", "keyrx-config", "keyrx-journal"],
    ),
    (
        "keyrx-migrate",
        &[
            "keyrx-engine",
            "keyrx-config",
            "keyrx_core",
            "keyrx_compiler",
        ],
    ),
    (
        "keyrx-host",
        &["keyrx-engine", "keyrx-config", "keyrx-journal"],
    ),
    // The arrow goes from a system to the host: the host has the trait, the
    // system implements it and builds the program.
    (
        "keyrx-os-linux",
        &[
            "keyrx-engine",
            "keyrx-host",
            // Tests only: the service has to send what the old engine sends.
            "keyrx_core",
            "keyrx-config",
            "keyrx-migrate",
        ],
    ),
];

/// Only tests may use these.
const FOR_TESTS: &[(&str, &str)] = &[
    ("keyrx-os-linux", "keyrx-config"),
    ("keyrx-os-linux", "keyrx-migrate"),
    ("keyrx-os-linux", "keyrx_core"),
];

/// Words the engine must not contain: they would let the same input give
/// another result.
const NOT_IN_ENGINE: &[&str] = &[
    "HashMap",
    "HashSet",
    "Instant",
    "SystemTime",
    "std::",
    "rand",
];

const LONGEST_FILE: usize = 420;

fn next() -> PathBuf {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    here.parent().unwrap().to_owned()
}

fn rust_files(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
}

fn packages() -> Vec<Value> {
    let output = Command::new(env!("CARGO"))
        .args([
            "metadata",
            "--no-deps",
            "--offline",
            "--format-version",
            "1",
        ])
        .current_dir(next())
        .output()
        .unwrap();
    assert!(output.status.success());
    let all: Value = serde_json::from_slice(&output.stdout).unwrap();
    all["packages"].as_array().unwrap().clone()
}

#[test]
fn crates_use_only_what_they_may() {
    let packages = packages();
    let ours: BTreeSet<&str> = packages
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    let inside = packages.iter().filter(|p| {
        let manifest = Path::new(p["manifest_path"].as_str().unwrap());
        manifest.starts_with(next())
    });
    let mut seen = 0;
    for package in inside {
        seen += 1;
        let name = package["name"].as_str().unwrap();
        let (_, may) = MAY_USE
            .iter()
            .find(|(n, _)| *n == name)
            .unwrap_or_else(|| panic!("{name} has no line in MAY_USE"));
        for dependency in package["dependencies"].as_array().unwrap() {
            let used = dependency["name"].as_str().unwrap();
            assert!(
                !ours.contains(used) || may.contains(&used),
                "{name} must not use {used}"
            );
            assert!(
                !FOR_TESTS.contains(&(name, used)) || dependency["kind"] == "dev",
                "only the tests of {name} may use {used}"
            );
            assert!(
                name != "keyrx-engine" || dependency["kind"] == "dev",
                "the engine uses nothing, but {used} was added"
            );
        }
    }
    assert_eq!(seen, MAY_USE.len());
}

#[test]
fn the_engine_has_no_clock_and_no_unordered_collection() {
    let mut files = Vec::new();
    rust_files(&next().join("engine/src"), &mut files);
    assert!(files.len() > 5);
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        for (at, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap();
            let words = || code.split(|c: char| !c.is_alphanumeric() && c != ':');
            for word in NOT_IN_ENGINE {
                let found =
                    words().any(|w| w == *word || word.ends_with(':') && w.starts_with(word));
                assert!(!found, "{}:{}: {word}", file.display(), at + 1);
            }
        }
    }
}

/// The form of the configuration is not final, so only one crate knows it.
#[test]
fn only_the_config_crate_knows_the_form_of_the_file() {
    for package in packages() {
        let manifest = Path::new(package["manifest_path"].as_str().unwrap());
        let name = package["name"].as_str().unwrap();
        if !manifest.starts_with(next()) || name == "keyrx-config" {
            continue;
        }
        for dependency in package["dependencies"].as_array().unwrap() {
            let used = dependency["name"].as_str().unwrap();
            assert!(!used.contains("toml"), "{name} must not use {used}");
        }
        let mut files = Vec::new();
        rust_files(&manifest.with_file_name("src"), &mut files);
        for file in files {
            let text = std::fs::read_to_string(&file).unwrap().to_lowercase();
            let code = text.lines().filter(|l| !l.trim_start().starts_with("//"));
            let named = code.filter(|l| l.contains("toml")).count();
            assert_eq!(named, 0, "{} names the form", file.display());
        }
    }
}

#[test]
fn files_stay_short_enough_to_read_at_once() {
    let mut files = Vec::new();
    rust_files(&next(), &mut files);
    for file in files {
        let lines = std::fs::read_to_string(&file).unwrap().lines().count();
        assert!(lines <= LONGEST_FILE, "{}: {lines} lines", file.display());
    }
}

#[test]
fn unsafe_code_is_forbidden() {
    for (name, _) in MAY_USE {
        let dir = next().join(name.trim_start_matches("keyrx-")).join("src");
        let root = ["lib.rs", "main.rs"].map(|f| dir.join(f));
        let root = root.iter().find(|f| f.exists()).unwrap();
        let text = std::fs::read_to_string(root).unwrap();
        // wasm-bindgen writes unsafe glue into keyrx-web. An operating system
        // may need it, but has to say so at each place.
        let allowed = *name == "keyrx-web"
            || name.starts_with("keyrx-os-") && text.contains("#![deny(unsafe_code)]")
            || text.contains("#![forbid(unsafe_code)]");
        assert!(allowed, "{name}");
    }
}
