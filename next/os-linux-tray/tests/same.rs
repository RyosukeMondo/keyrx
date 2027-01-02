//! The menus of the three systems and the list of programs of Linux say the
//! same words in the same order. All of them are in `next/settings/menu.json`.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
#![cfg(target_os = "linux")]

use serde_json::Value;

const MENU: &str = include_str!("../../settings/menu.json");
const OF_MACOS: &str = include_str!("../../os-macos/tools/menu/Menu.swift");
const OF_LINUX: &str = include_str!("../src/menu.rs");
const OF_WINDOWS: &str = include_str!("../../os-windows-tray/src/words.rs");
const IN_THE_LIST: &str = include_str!("../../os-linux/system/org.keyrx.settings.desktop");

fn menu() -> Value {
    serde_json::from_str(MENU).unwrap()
}

fn order(menu: &Value) -> Vec<&str> {
    let order = menu["order"].as_array().unwrap();
    order.iter().map(|id| id.as_str().unwrap()).collect()
}

#[test]
fn macos_and_linux_know_every_entry() {
    let menu = menu();
    for id in order(&menu) {
        let handled = |code: &str, how: &str| code.lines().any(|l| l.trim_start().starts_with(how));
        assert!(
            handled(OF_MACOS, &format!("case \"{id}\"")),
            "Menu.swift: {id}"
        );
        assert!(handled(OF_LINUX, &format!("\"{id}\"")), "menu.rs: {id}");
        // `help` has two texts.
        let texts = if id == "help" {
            vec!["permission", "problem"]
        } else {
            vec![id]
        };
        for text in texts {
            for language in ["ja", "en"] {
                assert!(menu[text][language].is_string(), "{text} in {language}");
            }
        }
    }
}

/// Windows has more of its own; these three it takes from there.
#[test]
fn windows_takes_the_first_entries_from_there() {
    for id in ["layout", "pause", "resume"] {
        assert!(OF_WINDOWS.contains(&format!("\"{id}\"")), "{id}");
    }
}

/// A copy of a text would stay behind when the text changes.
#[test]
fn no_system_has_a_copy_of_a_text() {
    let menu = menu();
    for (id, texts) in menu.as_object().unwrap() {
        for text in texts.as_object().into_iter().flat_map(|t| t.values()) {
            let quoted = format!("\"{}\"", text.as_str().unwrap());
            // Short words ("on") are words of everything.
            if quoted.chars().count() < 8 {
                continue;
            }
            for (name, code) in [
                ("macOS", OF_MACOS),
                ("Linux", OF_LINUX),
                ("Windows", OF_WINDOWS),
            ] {
                assert!(
                    !code.contains(&quoted),
                    "{name} has its own copy of {id}: {quoted}"
                );
            }
        }
    }
}

#[test]
fn the_list_of_programs_has_the_same_actions() {
    let menu = menu();
    let value = |group: &str, key: &str| {
        let (_, rest) = IN_THE_LIST.split_once(&format!("[{group}]\n")).unwrap();
        let lines = rest.lines().take_while(|l| !l.starts_with('['));
        let found = lines
            .filter_map(|l| l.split_once('='))
            .find(|(k, _)| *k == key);
        found.unwrap_or_else(|| panic!("no {key} in {group}")).1
    };
    let actions: Vec<_> = value("Desktop Entry", "Actions")
        .split_terminator(';')
        .collect();
    let expected: Vec<_> = order(&menu)
        .into_iter()
        .filter(|id| ["pause", "resume", "start", "stop"].contains(id))
        .collect();
    assert_eq!(actions, expected);
    for id in actions {
        let group = format!("Desktop Action {id}");
        assert_eq!(menu[id]["en"], value(&group, "Name"));
        assert_eq!(menu[id]["ja"], value(&group, "Name[ja]"));
        assert_eq!(value(&group, "Exec"), format!("/usr/bin/keyrx-tray {id}"));
    }
}
