//! Scripts through the process of their own.
#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::PathBuf;

use keyrx_app_core::script::{file_of, read};
use tempfile::TempDir;

/// Cargo builds the examples of a package before its tests.
fn program() -> PathBuf {
    let test = std::env::current_exe().unwrap();
    test.parent()
        .unwrap()
        .with_file_name("examples")
        .join("child")
}

fn folder(files: &[(&str, &str)]) -> TempDir {
    let dir = TempDir::new().unwrap();
    for (name, text) in files {
        fs::write(dir.path().join(name), text).unwrap();
    }
    dir
}

#[test]
fn a_script_gives_rules_with_places_and_a_copy() {
    let main = "device_start(\"*\");\nmap(\"A\", \"VK_B\");\nload(\"more.rhai\");\ndevice_end();";
    let dir = folder(&[("my.rhai", main), ("more.rhai", "\nmap(\"C\", \"VK_D\");")]);
    let shown = read(&program(), dir.path(), &dir.path().join("my.rhai")).unwrap();
    let mut places: Vec<_> = shown["places"]
        .as_array()
        .unwrap()
        .iter()
        .map(ToString::to_string)
        .collect();
    places.sort();
    assert_eq!(
        places,
        [
            r#"{"file":"more.rhai","line":2}"#,
            r#"{"file":"my.rhai","line":2}"#
        ]
    );
    let copy = shown["copy"].as_str().unwrap();
    assert!(copy.starts_with("# Made from the script my.rhai"), "{copy}");
    assert_eq!(
        fs::read_to_string(dir.path().join("my.rhai")).unwrap(),
        main
    );
}

#[test]
fn a_mistake_has_its_place() {
    let dir = folder(&[
        ("my.rhai", "load(\"more.rhai\");"),
        ("more.rhai", "\nmapp();"),
    ]);
    let refusal = read(&program(), dir.path(), &dir.path().join("my.rhai")).unwrap_err();
    assert_eq!(refusal.kind, "bad_profile");
    let place = &refusal.problems.first().unwrap()["place"];
    assert_eq!(place.to_string(), r#"{"file":"more.rhai","line":2}"#);
}

#[test]
fn only_scripts_open_beside_a_script() {
    let dir = folder(&[
        ("a.rhai", ""),
        ("b.rhai", ""),
        ("secret.txt", ""),
        ("c.toml", ""),
    ]);
    let at = |name: &str| dir.path().join(name);
    let of = |profile: &str, place| file_of(at(profile), dir.path(), place);
    assert_eq!(of("a.rhai", Some("b.rhai")), at("b.rhai"));
    assert_eq!(of("a.rhai", Some("secret.txt")), at("a.rhai"));
    assert_eq!(of("a.rhai", Some("none.rhai")), at("a.rhai"));
    assert_eq!(of("c.toml", Some("a.rhai")), at("c.toml"));
    assert_eq!(of("a.rhai", None), at("a.rhai"));
}
