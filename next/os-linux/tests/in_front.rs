//! Which program is in front, on real desktops without a screen.
//!
//! They come in a container: `scripts/uinput-tests.sh in_front`.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
#![allow(clippy::expect_used)]

mod desktop;
mod pretend;

use std::process::Command;
use std::time::{Duration, Instant};

use desktop::{Desktop, Watcher, TITLE};
use nix::sys::signal::Signal;
use pretend::service::Service;
use pretend::{pause, wait_until, Pretend};

/// The same for every desktop: windows open, close, and the desktop hangs and
/// ends. Returns all that was said.
fn windows_come_and_go(desktop: &mut Desktop) -> Vec<String> {
    let mut watcher = desktop.watch();
    watcher.hears("(no window)");
    let first = desktop.window("First");
    watcher.hears("\"First\"");
    let second = desktop.window("Second");
    watcher.hears("\"Second\"");
    desktop.close(second);
    watcher.hears("\"First\"");
    desktop.signal(Signal::SIGSTOP);
    watcher.hears_within("(not known: the desktop does not answer)", 9);
    desktop.signal(Signal::SIGCONT);
    watcher.hears("\"First\"");
    desktop.close(first);
    watcher.hears("(no window)");
    let _last = desktop.window("Last");
    watcher.hears("\"Last\"");
    desktop.signal(Signal::SIGKILL);
    let error = watcher.ends();
    assert!(error.contains("the desktop is gone"), "{error}");
    let said = watcher.said();
    assert!(!said.iter().any(|line| line.contains(TITLE)), "{said:?}");
    assert!(!error.contains(TITLE), "{error}");
    said
}

#[test]
#[ignore = "needs a container: scripts/uinput-tests.sh in_front"]
fn x11() {
    let mut desktop = Desktop::x11(61);
    let mut before = desktop.watch();
    before.hears("(not known: no window manager runs that tells it (EWMH))");
    let manager = desktop.start("openbox", &[]);
    before.hears("(no window)");
    // Openbox leaves its marks on the root window when it is killed.
    let window = desktop.window("Marked");
    before.hears("\"Marked\"");
    // It could be any, which is not the same as none.
    let nameless = desktop.window_without_a_name();
    before.hears("(not known: the program of the window in front does not say its name)");
    desktop.close(nameless);
    before.hears("\"Marked\"");
    desktop.close(manager);
    before.hears("(not known: no window manager runs that tells it (EWMH))");
    desktop.close(window);
    drop(before);
    desktop.start("openbox", &[]);
    windows_come_and_go(&mut desktop);
}

#[test]
#[ignore = "needs a container: scripts/uinput-tests.sh in_front"]
fn x11_lets_nobody_in_without_the_cookie() {
    let mut desktop = Desktop::x11(62);
    desktop.set("XAUTHORITY", "/nowhere");
    let error = desktop.watch().ends();
    assert!(error.contains("X11 (:62)"), "{error}");
    assert!(error.contains("XAUTHORITY"), "{error}");
}

#[test]
#[ignore = "needs a container: scripts/uinput-tests.sh in_front"]
fn sway() {
    windows_come_and_go(&mut Desktop::sway());
}

/// While a session starts, the desktop can have its socket long before it
/// answers. `keyrx apps` starts then, once, so it must not give up.
#[test]
#[ignore = "needs a container: scripts/uinput-tests.sh in_front"]
fn a_desktop_that_is_only_starting_is_waited_for() {
    let mut x11 = Desktop::x11(64);
    x11.start("openbox", &[]);
    x11.watch().hears("(no window)");
    for desktop in [Desktop::sway(), x11] {
        desktop.signal(Signal::SIGSTOP);
        let mut watcher = desktop.watch();
        watcher.hears("(not known: the desktop does not answer)");
        pause(5_000);
        desktop.signal(Signal::SIGCONT);
        watcher.hears("(no window)");
    }
}

#[test]
#[ignore = "needs a container: scripts/uinput-tests.sh in_front"]
fn kde_with_and_without_the_desktop_file() {
    let desktop = Desktop::kde(false);
    let mut watcher = desktop.watch();
    let line = watcher.next(5);
    assert!(line.contains("keyrx-apps.desktop"), "{line}");
    drop((watcher, desktop));
    let mut desktop = Desktop::kde(true);
    desktop.set("KEYRX_WITHOUT_KDE", "1");
    let line = desktop.watch().next(5);
    assert!(line.contains("was told not to ask KDE"), "{line}");
    desktop.set("KEYRX_WITHOUT_KDE", "0");
    windows_come_and_go(&mut desktop);
}

#[test]
#[ignore = "needs a container: scripts/uinput-tests.sh in_front"]
fn gnome_on_wayland_does_not_tell() {
    let desktop = Desktop::gnome();
    let line = desktop.watch().next(5);
    assert!(
        line.contains("GNOME on Wayland tells it to no program"),
        "{line}"
    );
}

#[test]
#[ignore = "needs a container: scripts/uinput-tests.sh in_front"]
fn without_a_desktop_it_says_so() {
    let error = Watcher::start(&[]).ends();
    assert!(error.contains("no desktop session"), "{error}");
}

const RULES: &str = r#"version = 1
[[keyboard]]
match = "*"
[keyboard.keys]
F13 = "F14"
[[keyboard.when]]
app = "Game"
[keyboard.when.keys]
F13 = "F15"
[[keyboard.when]]
app = "!Game"
[keyboard.when.keys]
F13 = "F16"
"#;

/// What the status says of rules for single programs.
fn off(service: &Service) -> Option<String> {
    let status = service.ok(&["status"]);
    let because = status["app_rules_off"]["because"].as_str();
    let notes = status["notes"].to_string();
    if let Some(because) = because {
        assert!(notes.contains(because), "{notes}");
    }
    because.map(str::to_owned)
}

#[test]
#[ignore = "needs a container: scripts/uinput-tests.sh in_front"]
fn rules_follow_the_window_and_end_with_their_source() {
    let mut desktop = Desktop::x11(63);
    desktop.start("openbox", &[]);
    let mut keyboard = Pretend::new("front");
    let service = Service::start(&keyboard, RULES);
    let mut out = service.output();
    let watch = desktop.watcher();
    let mut step = 0;
    let mut tap = |what: &str| {
        // The news of a window takes a moment.
        let (start, mut typed) = (Instant::now(), String::new());
        while typed != format!("+{what} -{what}") {
            let late = start.elapsed() > Duration::from_secs(6);
            assert!(
                !late,
                "step {step}: {typed} for {what}; {}",
                watch().next(5)
            );
            keyboard.tap("F13");
            pause(20);
            typed = out.typed();
        }
        step += 1;
    };
    assert!(off(&service).unwrap().contains("`keyrx apps` does not run"));
    let begin = |desktop: &Desktop| {
        let mut apps: Command = service.command(&["apps"]);
        desktop.put_into(&mut apps);
        apps.spawn().unwrap()
    };
    tap("F14");
    let mut apps = begin(&desktop);
    desktop::wait_until("the source", || off(&service).is_none());
    tap("F16");
    let _game = desktop.window("Game");
    tap("F15");
    let other = desktop.window("Other");
    tap("F16");
    desktop.close(other);
    tap("F15");

    // It hangs: off after 10 s, with a reason.
    let id = nix::unistd::Pid::from_raw(apps.id().cast_signed());
    let stopped = service.signal(id, Signal::SIGSTOP);
    while off(&service).is_none() {
        assert!(stopped.elapsed() < Duration::from_secs(12), "for ever");
        pause(100);
    }
    println!("off after {:?}", stopped.elapsed());
    tap("F14");
    assert!(off(&service).unwrap().contains("does not answer"));
    service.signal(id, Signal::SIGCONT);
    wait_until("the source again", || off(&service).is_none());
    tap("F15");

    // It ends: off at once.
    let killed = Instant::now();
    apps.kill().unwrap();
    wait_until("the end of it", || off(&service).is_some());
    println!("off {:?} after the kill", killed.elapsed());
    apps.wait().unwrap();
    tap("F14");
    assert!(off(&service).unwrap().contains("has ended"));

    // It outlives a service that starts again, but not its desktop.
    let mut apps = begin(&desktop);
    desktop::wait_until("another source", || off(&service).is_none());
    service.signal(service.worker(), Signal::SIGKILL);
    pause(500);
    service.wait_until_held();
    wait_until("the same source", || off(&service).is_none());
    desktop.signal(Signal::SIGKILL);
    wait_until("the end with the desktop", || {
        apps.try_wait().unwrap().is_some()
    });
    assert!(off(&service).unwrap().contains("has ended"));

    // No name of a program and no title is in any file or message.
    let mut search = Command::new("grep");
    search.args(["-rlE", &format!("{TITLE}|Other")]);
    let files = search.arg(service.folder.path()).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&files.stdout), "");
}
