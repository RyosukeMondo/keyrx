//! A script means the same as it did: `keyrx-script` gives the keymap that the
//! old compiler and `convert` give.
#![allow(clippy::unwrap_used, clippy::panic, clippy::cast_possible_truncation)]
#![allow(clippy::indexing_slicing)]

mod generator;
mod odd;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use generator::{write, RULE_CALLS};
use keyrx_engine::{Block, Keymap, Rule, RuleId};
use keyrx_migrate::check::check;
use keyrx_migrate::random::Random;
use keyrx_migrate::{convert, load};
use keyrx_profile::{same_meaning, Loaded};

/// Without lines, which the old compiler does not give.
fn bare(keymap: &Keymap) -> Keymap {
    let line_0 = |rule: &Rule| Rule {
        line: 0,
        ..rule.clone()
    };
    let block = |b: &Block| Block::new(b.pattern.clone(), b.rules().iter().map(line_0).collect());
    Keymap {
        blocks: keymap.blocks.iter().map(block).collect(),
        layers: keymap.layers.clone(),
    }
}

/// `None` if both reject the script, else what is different.
fn compare(path: &Path) -> Result<Option<Loaded>, String> {
    let new = keyrx_profile::load(path);
    match (load(path), new) {
        (Ok(old), Ok(new)) if bare(&convert(&old).keymap) == bare(&new.keymap) => Ok(Some(new)),
        (Ok(old), Ok(new)) => {
            let (old, new) = (convert(&old).keymap, bare(&new.keymap));
            Err(format!("old {old:#?}\nnew {new:#?}"))
        }
        (Err(_), Err(problems)) => {
            if std::env::var_os("KEYRX_WHY").is_some() {
                println!("both reject: {}", problems[0]);
            }
            Ok(None)
        }
        (Ok(_), Err(problems)) => Err(format!("only the new one rejects: {}", problems[0])),
        (Err(old), Ok(_)) => Err(format!("only the old one rejects: {old}")),
    }
}

fn scripts_in(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() && !["target", "node_modules", ".git"].contains(&&*name) {
            scripts_in(&path, found);
        } else if name.ends_with(".rhai") {
            found.push(path);
        }
    }
}

#[test]
fn every_script_of_the_repository() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut scripts = Vec::new();
    scripts_in(&root, &mut scripts);
    scripts.sort();
    let mut accepted = 0;
    for path in &scripts {
        let same = compare(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        accepted += usize::from(same.is_some());
    }
    println!("{accepted} of {} accepted by both", scripts.len());
    assert!(accepted >= 25, "{accepted} of {}", scripts.len());
}

/// Typing on the old engine with the old compiler, and on the new engine with
/// the new crate. `KEYRX_EVENTS=1000000` for the long run.
#[test]
fn the_examples_type_the_same() {
    let events = std::env::var("KEYRX_EVENTS").ok();
    let events: u64 = events.and_then(|n| n.parse().ok()).unwrap_or(20_000);
    let mut scripts = Vec::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    scripts_in(&root.join("examples"), &mut scripts);
    let mut total = 0;
    for path in &scripts {
        let keymap = Arc::new(keyrx_profile::load(path).unwrap().keymap);
        let report = check(&load(path).unwrap(), &keymap, 11 << 40, events);
        assert!(report.differences.is_empty(), "{path:?} {report:?}");
        total += report.events;
    }
    println!(
        "{} examples, {total} key events, 0 differences",
        scripts.len()
    );
    assert!(scripts.len() >= 9 && total > events);
}

/// The files of a stdlib are for the inside of a block.
#[test]
fn stdlib_inside_a_block() {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("stdlib-user");
    std::fs::create_dir_all(folder.join("stdlib")).unwrap();
    let stdlib = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../stdlib");
    for name in ["shift.rhai", "ctrl.rhai"] {
        std::fs::copy(stdlib.join(name), folder.join("stdlib").join(name)).unwrap();
    }
    let main = folder.join("main.rhai");
    let text = "device_start(\"*\");\nmap(\"CapsLock\", \"MD_00\");\nmap(\"RAlt\", \"MD_01\");\n\
        when_start(\"MD_00\");\nload(\"shift.rhai\");\nwhen_end();\n\
        when_start(\"MD_01\");\nload(\"ctrl.rhai\");\nwhen_end();\ndevice_end();\n";
    std::fs::write(&main, text).unwrap();
    let loaded = compare(&main).unwrap().unwrap();
    assert!(loaded.keymap.blocks[0].rules().len() > 80);
    let place = loaded.places.of(0, RuleId(0)).unwrap();
    assert!(place.file.ends_with("stdlib/shift.rhai"), "{place}");
    assert_eq!(place.line, 15);
}

/// Profiles of the owner, where this computer has a copy; names nothing.
#[test]
fn private_profiles() {
    let Some(home) = std::env::var_os("HOME") else {
        return;
    };
    let folder = Path::new(&home).join(".local/share/keyrx-rebuild/owner-config");
    if !folder.is_dir() {
        println!("not here: skipped");
        return;
    }
    let mut scripts = Vec::new();
    scripts_in(&folder, &mut scripts);
    let same = |path: &PathBuf| compare(path).map(|l| l.is_some());
    let results: Vec<_> = scripts.iter().map(same).collect();
    let accepted = results.iter().filter(|r| **r == Ok(true)).count();
    let rejected = results.iter().filter(|r| **r == Ok(false)).count();
    println!(
        "{} scripts, {accepted} accepted by both, {rejected} by neither",
        scripts.len()
    );
    assert_eq!(
        accepted + rejected,
        scripts.len(),
        "a private profile differs"
    );
}

/// `KEYRX_SCRIPTS=20000` for the long run.
#[test]
fn random_scripts() {
    let count = std::env::var("KEYRX_SCRIPTS").ok();
    let count: u64 = count.and_then(|n| n.parse().ok()).unwrap_or(1_500);
    let workers = 5;
    let results: Vec<[u64; 3]> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..workers)
            .map(|w| scope.spawn(move || (w..count).step_by(5).map(random_script).collect()))
            .collect();
        let done = threads.into_iter().map(|t| t.join().unwrap());
        done.collect::<Vec<Vec<_>>>().concat()
    });
    let sum = |at: usize| results.iter().map(|r| r[at]).sum::<u64>();
    let (accepted, rules, files) = (sum(0), sum(1), sum(2));
    println!("{count} scripts: {accepted} accepted by both, {rules} rules, {files} loaded files");
    assert!(
        accepted * 10 > count * 6 && rules > count * 5,
        "{accepted} {rules}"
    );
}

/// Whether both accept it, how many rules, how many loaded files.
fn random_script(seed: u64) -> [u64; 3] {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("scripts/{seed}"));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("stdlib")).unwrap();
    let written = write(&mut Random(seed));
    for (name, text) in &written.files {
        std::fs::write(folder.join(name), text).unwrap();
    }
    let main = folder.join("main.rhai");
    std::fs::write(&main, &written.main).unwrap();
    let result = compare(&main);
    let loaded = result.unwrap_or_else(|e| panic!("{}: {e}", main.display()));
    let Some(loaded) = loaded else {
        std::fs::remove_dir_all(&folder).unwrap();
        return [0, 0, 0];
    };
    assert_eq!(
        keyrx_profile::load(&main),
        Ok(loaded.clone()),
        "another time"
    );
    let copy = keyrx_profile::editable_copy(&loaded, "main.rhai").unwrap();
    let copy = keyrx_config::parse(&copy).unwrap_or_else(|e| panic!("{}: {e:?}", main.display()));
    assert!(same_meaning(&copy, &loaded.keymap), "{}", main.display());
    let mut rules = 0;
    for (block, b) in loaded.keymap.blocks.iter().enumerate() {
        for (id, rule) in (0..).map(RuleId).zip(b.rules()) {
            let place = loaded.places.of(block, id).unwrap();
            let text = std::fs::read_to_string(&place.file).unwrap();
            let line = text.lines().nth(place.line as usize - 1).unwrap();
            let call = RULE_CALLS.iter().any(|call| line.trim().starts_with(call));
            assert!(call && rule.line == place.line, "{place}: {line}");
            rules += 1;
        }
    }
    let files = loaded.places.files().len() as u64 - 1;
    std::fs::remove_dir_all(&folder).unwrap();
    [1, rules, files]
}
