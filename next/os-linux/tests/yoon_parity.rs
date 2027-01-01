//! Real evdev and uinput inside a disposable guest. Inject only the IME and
//! focus notifications, which the Linux desktop observer cannot supply here.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#[allow(clippy::indexing_slicing)]
mod pretend;
#[path = "../../host/tests/fixtures/yoon.rs"]
mod yoon;
use keyrx_host::{
    beat::Unwatched,
    choice::Choice,
    load::{Loader, ProfileFiles},
    orders::{Desk, Order, Profile},
    others::Others,
    Os, Service, Setup,
};
use keyrx_os_linux::Linux;
use pretend::{pause, reader, Eyes, Pretend};

#[test]
#[ignore = "needs /dev/uinput in an isolated guest"]
fn yoon_output() {
    let mut k = Pretend::new("yoon");
    let os = Linux::open().unwrap();
    let (desk, orders) = Desk::new(os.waker());
    let setup = Setup {
        choice: Choice::Named(vec![k.name.clone()]),
        profile: Some(Profile {
            name: "test".into(),
            loaded: ProfileFiles::in_this_process()
                .read_plain(yoon::PROFILE)
                .unwrap(),
        }),
        trial: 15_000_000,
        crashes: 0,
        block: None,
        notes: vec![],
        why_blocked: vec![],
        record_without_session: false,
        others: Others::default(),
    };
    let mut service = Service::new(os, Unwatched, orders, setup).unwrap();
    let output = format!("keyrx-out-{}", std::process::id());
    let mut eyes = Eyes::on(&output, true);
    let state = reader(&output);
    let mut turn = |order: Option<Order>| {
        if let Some(o) = order {
            assert!(desk.give(o));
        }
        let (tx, rx) = std::sync::mpsc::channel();
        assert!(desk.give(Order::Status(tx)));
        assert_eq!(service.turn().unwrap(), None);
        rx.recv().unwrap()
    };
    turn(None);
    assert_eq!(turn(None).keyboards_held, 1);
    let mut wrong = vec![];
    for &(name, steps, expected) in yoon::CASES {
        for word in steps.split_whitespace() {
            match word.split_at(1) {
                ("+" | "-", key) => {
                    k.key(key, word.starts_with('+'));
                    turn(None);
                }
                (">", key) => k.down(key),
                (":", app) => yoon::focus(app, |o| {
                    turn(Some(o));
                }),
                _ if matches!(word, "on" | "off") => {
                    turn(Some(yoon::ime(word == "on")));
                }
                _ => panic!("{word}"),
            }
        }
        let status = turn(None);
        pause(20);
        let got = eyes.typed();
        let clear = state.get_key_state().unwrap().iter().next().is_none()
            && status.layers_on.is_empty()
            && status.keyboards_held == 1;
        println!("\nYOON {name} {clear} [{got}]");
        if !clear || got != expected {
            wrong.push((name, got, expected));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}
