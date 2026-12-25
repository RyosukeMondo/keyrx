//! The message on the screen, shown by a pretend desktop on a bus of its own.
#![allow(clippy::unwrap_used, clippy::panic)]
#![cfg(target_os = "linux")]

mod bus;

use bus::{bus, Script};
use keyrx_host::notice::Notice;
use keyrx_os_linux::show_notices_at;

const DESKTOP: &str = include_str!("pretend/desktop.py");

#[test]
fn it_says_who_asks_and_what_the_keys_mean_and_goes_away() {
    let Some(bus) = bus() else { return };
    let desktop = Script::start(&bus, "desktop.py", DESKTOP);
    desktop.done();
    let mut show = show_notices_at(bus.address.clone());
    assert!(show(None), "nothing to take away");
    let (program, japanese) = ("/usr/bin/evil (77)", false);
    let asks = Notice::Asks { program, japanese }.text();
    assert!(show(Some(&asks)));
    let shown = desktop.hear();
    let [app, number, title, body, shape] = shown.split('|').collect::<Vec<_>>()[..] else {
        panic!("{shown}");
    };
    assert_eq!((app, number, shape), ("keyrx", "7", "(0, 2, 15000)"));
    assert_eq!(title, "Record what you type?");
    assert!(body.contains(program) && body.contains("ALLOWS"), "{body}");

    // The next one takes its place, also in Japanese.
    let japanese = true;
    let records = Notice::Records { program, japanese }.text();
    assert!(show(Some(&records)));
    let shown = desktop.hear();
    assert!(
        shown.starts_with("keyrx|7|keyrx が入力を記録しています|"),
        "{shown}"
    );
    assert!(shown.contains(program), "{shown}");
    assert!(show(None));
    assert_eq!(desktop.hear(), "close 7");
}

#[test]
fn it_is_known_when_nothing_can_be_shown_and_a_new_desktop_is_found() {
    let Some(bus) = bus() else { return };
    let (program, japanese) = ("x", false);
    let text = Notice::Asks { program, japanese }.text();
    let mut nowhere = show_notices_at("unix:path=/nonexistent/bus".into());
    assert!(!nowhere(Some(&text)));
    let mut show = show_notices_at(bus.address.clone());
    assert!(!show(Some(&text)), "a bus without a desktop");
    for _ in 0..2 {
        let desktop = Script::start(&bus, "desktop.py", DESKTOP);
        desktop.done();
        assert!(show(Some(&text)));
        assert!(desktop.hear().starts_with("keyrx|"));
    }
}
