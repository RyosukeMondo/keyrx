//! The program itself, on a bus with a pretend panel. No service runs here and
//! no keyboard is used.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
#![cfg(target_os = "linux")]

#[path = "../../os-linux/tests/bus/mod.rs"]
mod bus;

use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use bus::{bus, Bus, Ends, Script};
use serde_json::Value;

const PANEL: &str = include_str!("pretend/panel.py");

fn program(bus: &Bus, arguments: &[&str]) -> Ends {
    let home = bus.folder.path();
    let mut program = Command::new(env!("CARGO_BIN_EXE_keyrx-tray"));
    program.args(arguments).env_clear().stdin(Stdio::null());
    program.env("DBUS_SESSION_BUS_ADDRESS", &bus.address);
    program.env("HOME", home).env("XDG_RUNTIME_DIR", home);
    program.env("KEYRX_SOCKET", home.join("no-service"));
    program
        .env("LANG", "ja_JP.UTF-8")
        .env("PATH", "/usr/bin:/bin");
    Ends(program.spawn().unwrap())
}

fn ended(program: &mut Ends) -> bool {
    let until = Instant::now() + Duration::from_secs(10);
    while Instant::now() < until {
        if let Some(code) = program.0.try_wait().unwrap() {
            return code.success();
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

fn words() -> Value {
    serde_json::from_str(include_str!("../../settings/menu.json")).unwrap()
}

#[test]
fn a_panel_gets_the_picture_and_the_menu_of_all_systems_and_quit_ends_the_sign() {
    let bus = bus();
    let mut panel = Script::start(&bus, "panel.py", PANEL);
    panel.done();
    let mut sign = program(&bus, &[]);
    assert_eq!(panel.hear(), "here");

    // A second one goes away by itself and leaves the first alone.
    assert!(ended(&mut program(&bus, &[])));
    assert!(sign.0.try_wait().unwrap().is_none());

    writeln!(panel.process.0.stdin.as_mut().unwrap(), "menu").unwrap();
    let shown: Value = serde_json::from_str(&panel.hear()).unwrap();
    for picture in shown["pictures"].as_array().unwrap() {
        let [width, height, bytes] = [0, 1, 2].map(|at| picture[at].as_u64().unwrap());
        assert_eq!(width * height * 4, bytes);
    }
    let menu = shown["menu"].as_array().unwrap();
    assert!(menu[0][0].as_str().unwrap().starts_with("keyrx: "));
    assert_eq!(menu[0][1], false, "the first line is only to read");
    let words = words();
    let quit = words["quit"]["ja"].as_str().unwrap();
    assert_eq!(menu.last().unwrap()[0], quit);
    if cfg!(feature = "viewer") {
        assert!(menu.iter().any(|line| line[0] == words["layout"]["ja"]));
    }

    panel.say(&format!("click {quit}"));
    assert!(ended(&mut sign));
}

#[test]
fn at_sign_in_nothing_is_shown_to_a_user_who_has_not_allowed_it() {
    let bus = bus();
    assert!(ended(&mut program(&bus, &["--at-sign-in"])));
}

/// What is chosen in the list of programs cannot fail without a word.
#[test]
fn an_entry_that_fails_says_so() {
    let bus = bus();
    for entry in ["pause", "resume", "stop"] {
        assert!(!ended(&mut program(&bus, &[entry])), "{entry}");
    }
}
