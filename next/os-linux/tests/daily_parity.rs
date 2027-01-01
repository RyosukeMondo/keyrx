//! Run only on a disposable Linux guest with a synthetic input device.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#[path = "../../host/tests/fixtures/daily.rs"]
mod daily;
#[allow(clippy::indexing_slicing)]
mod pretend;

use keyrx_os_linux::code_of;
use pretend::service::Service;
use pretend::{key, pause, reader, Eyes, Pretend};

#[test]
#[ignore = "needs /dev/uinput in an isolated guest"]
fn daily_output_and_release() {
    replay(daily::PROFILE, daily::CASES);
}

#[test]
#[ignore = "needs /dev/uinput in an isolated guest"]
fn modifier_exchange() {
    replay(daily::EXCHANGE_PROFILE, daily::EXCHANGES);
}

fn replay(profile: &str, cases: &[daily::Case]) {
    let mut keyboard = Pretend::new("daily");
    let mut direct = Eyes::on(&keyboard.name, false);
    let service = Service::start(&keyboard, profile);
    let mut out = service.output();
    let output = reader(&service.output_name());
    let source = reader(&keyboard.name);
    let mut failures = Vec::new();
    for case in cases {
        for word in case.input.split_whitespace() {
            let (op, arg) = word.split_at(1);
            match (op, arg) {
                ("+", k) => keyboard.down(k),
                ("-", k) => keyboard.up(k),
                ("=", k) => keyboard.raw(code_of(key(k)).unwrap(), 2),
                ("@", ms) => pause(ms.parse().unwrap()),
                ("!", "pause") => {
                    service.ok(&["pause"]);
                }
                ("!", "resume") => {
                    service.ok(&["resume"]);
                    service.wait_until_held();
                }
                _ => panic!("unknown action {word}"),
            }
        }
        pause(250);
        let status = service.ok(&["status"]);
        let empty = output.get_key_state().unwrap().iter().next().is_none()
            && source.get_key_state().unwrap().iter().next().is_none()
            && status
                .get("layers_on")
                .unwrap()
                .as_array()
                .unwrap()
                .is_empty()
            && status.get("keyboards_held").unwrap() == 1;
        let got = out.typed();
        let plain = direct.typed();
        println!(
            "\nCASE {} {empty} [{got}] direct=[{plain}] windows=[{}]",
            case.name, case.windows
        );
        let expected_plain = if case.name == "pause_held" {
            "-CapsLock"
        } else {
            ""
        };
        if !empty || got != case.linux || plain != expected_plain {
            failures.push((case.name, got, case.linux, plain, empty));
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}
