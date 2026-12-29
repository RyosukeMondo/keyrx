//! Every example in `docs/rebuild/25-scripts.md` runs, does what the settings
//! under it do, and every function has one.
#![allow(clippy::unwrap_used, clippy::panic, clippy::string_slice)]

use std::sync::Arc;

use keyrx_profile::{load_text, same_meaning, Form, Host, Imported, Importer};

const DOCUMENT: &str = include_str!("../../../docs/rebuild/25-scripts.md");

/// The files that the examples load.
struct Files;

impl Importer for Files {
    fn import(&self, _: &str, path: &str, _: usize) -> Result<Imported, String> {
        let text = match path {
            "arrows.rhai" => "map(\"H\", \"VK_Left\");\nmap(\"L\", \"VK_Right\");",
            "tools.rhai" => "fn swap(a, b) { map(a, \"VK_\" + b); map(b, \"VK_\" + a); }",
            _ => return Err("no such file".into()),
        };
        Ok(Imported {
            name: path.into(),
            text: text.into(),
        })
    }
}

/// The blocks of `kind` in `text`, in order.
fn blocks<'t>(text: &'t str, kind: &str) -> Vec<&'t str> {
    let fence = format!("```{kind}\n");
    let after = text.split(fence.as_str()).skip(1);
    after.map(|t| t.split("```").next().unwrap()).collect()
}

#[test]
fn every_example_does_what_it_says() {
    let host = Host::only(Arc::new(Files));
    let (scripts, settings) = (blocks(DOCUMENT, "rhai"), blocks(DOCUMENT, "toml"));
    assert!(scripts.len() == settings.len() && scripts.len() >= 15);
    for (script, settings) in scripts.into_iter().zip(settings) {
        let whole = if script.starts_with("device_start(") {
            script.to_owned()
        } else {
            format!("device_start(\"*\");\n{script}device_end();")
        };
        let ran = load_text("example", &whole, Form::Script, &host);
        let ran = ran.unwrap_or_else(|e| panic!("{script}\n{e:?}"));
        // An example may show a layer key without rules for the layer.
        let mut notes = ran.notes.iter().map(|n| n.message.as_str());
        assert!(notes.all(|n| n.contains("switching it")), "{script}");
        let head = if settings.contains("[[keyboard]]") {
            "version = 1\n"
        } else {
            "version = 1\n[[keyboard]]\n"
        };
        let same = load_text("same", &format!("{head}{settings}"), Form::Settings, &host);
        let same = same.unwrap_or_else(|e| panic!("{settings}\n{e:?}"));
        assert!(
            same_meaning(&ran.keymap, &same.keymap),
            "{script}\n{settings}"
        );
    }
}

#[test]
fn every_function_has_a_section_with_an_example() {
    let mut names = 0;
    for name in keyrx_script::functions() {
        let title = format!("\n### {name}\n");
        let (_, section) = DOCUMENT
            .split_once(&title)
            .unwrap_or_else(|| panic!("{name} has no section"));
        let end = section.find("\n## ").unwrap_or(section.len());
        let example = blocks(&section[..end], "rhai");
        let first = example
            .first()
            .unwrap_or_else(|| panic!("{name} has no example"));
        assert!(first.contains(&format!("{name}(")), "{name}: {first}");
        names += 1;
    }
    assert_eq!(names, 27);
}

/// The examples of this repository as settings files, each with a slip:
/// always an answer.
#[test]
fn a_slip_in_a_real_file_gets_an_answer() {
    let examples = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut files = 0;
    for entry in std::fs::read_dir(examples).unwrap() {
        let path = entry.unwrap().path();
        if Form::of(&path) != Some(Form::Script) {
            continue;
        }
        files += 1;
        let text = keyrx_profile::editable_copy(&keyrx_profile::load(&path).unwrap(), "x").unwrap();
        let host = Host::only(Arc::new(Files));
        let answers = |text: &str| {
            if let Err(problems) = load_text("x", text, Form::Settings, &host) {
                let lines = text.split('\n').count();
                let inside = |line: u32| line as usize <= lines;
                assert!(problems.iter().all(|p| inside(p.place.line)), "{text}");
            }
        };
        // Whole files take longer than their beginnings, so not every place.
        let places = text.char_indices().map(|(at, _)| at);
        for at in places.step_by(1 + text.len() / 1500) {
            let (before, after) = text.split_at(at);
            answers(before);
            let mut words = after.splitn(3, ' ');
            let [Some(a), Some(b), Some(rest)] = [(); 3].map(|()| words.next()) else {
                continue;
            };
            answers(&format!("{before}{b} {rest}"));
            answers(&format!("{before}{a} {a} {b} {rest}"));
            answers(&format!("{before}{b} {a} {rest}"));
        }
    }
    assert!(files >= 9);
}
