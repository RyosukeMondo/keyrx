//! Rules for single keyboards, with pretend drivers that mark the keys.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

mod common;

use common::{place, Bench};
use keyrx_engine::Key;
use keyrx_host::orders::Order;
use keyrx_host::os::Signal;
use keyrx_host::protocol::{Device, DeviceState};
use keyrx_host::Os;
use keyrx_os_windows::board::Board;
use keyrx_os_windows::drivers::{look, Plugged, Seen, Theirs};
use keyrx_os_windows::fake::{Drivers, Pc};
use keyrx_os_windows::machine::{Machine, Press};
use keyrx_os_windows::marks::theirs::number_of;
use keyrx_os_windows::os::Windows;

const PAD: &str = r"HID\VID_04D9&PID_A02A\7&AAAA&0&0000";
const DESK: &str = r"HID\VID_046D&PID_C31C\7&BBBB&0&0000";
const TWIN: &str = r"HID\VID_046D&PID_C31C\7&CCCC&0&0000";
const RULES: &str = "version = 1\n[[keyboard]]\nmatch = \"*Keypad*\"\n[keyboard.keys]\nA = \"C\"\n\
                     [[keyboard]]\nmatch = \"*\"\n[keyboard.keys]\nA = \"D\"\n";

fn model(path: &str) -> String {
    path.rsplit_once('\\').unwrap().0.to_owned()
}

fn plugged(path: &str, product: &str) -> Plugged {
    Plugged {
        path: path.into(),
        hardware_ids: vec![model(path)],
        product: Some(product.into()),
    }
}

/// The answer of kbdaddid: number, whether a map is on, hardware id.
fn list(keyboards: &[(u16, bool, String)]) -> Theirs {
    let mut bytes = (keyboards.len() as u32).to_le_bytes().to_vec();
    for (number, map, id) in keyboards {
        for value in [u32::from(*number) << 16, 1, u32::from(*map)] {
            bytes.extend(value.to_le_bytes());
        }
        let mut letters: Vec<u16> = id.encode_utf16().collect();
        letters.resize(256, 0);
        bytes.extend(letters.iter().flat_map(|l| l.to_le_bytes()));
        bytes.extend([0; 4]);
    }
    Theirs::Answer(bytes)
}

fn hashed(paths: &[&str]) -> Theirs {
    let one = |path: &&str| (number_of(path), false, model(path));
    list(&paths.iter().map(one).collect::<Vec<_>>())
}

fn mark(path: &str) -> usize {
    usize::from(number_of(path)) << 16
}

/// A keypad and two equal keyboards.
fn three() -> Drivers {
    Drivers {
        theirs: hashed(&[PAD, DESK, TWIN]),
        plugged: vec![
            plugged(PAD, "Tiny Keypad"),
            plugged(DESK, "Desk Keyboard"),
            plugged(TWIN, "Desk Keyboard"),
        ],
        ..Drivers::default()
    }
}

fn stroke(b: &mut Bench, extra: usize, name: &str) {
    for down in [true, false] {
        b.pc.key_from(extra, place(name), down);
        b.turn();
    }
}

fn devices(b: &mut Bench) -> Vec<Device> {
    let (reply, answer) = std::sync::mpsc::channel();
    b.order(Order::Devices(reply));
    answer.recv().unwrap()
}

fn names(b: &mut Bench) -> Vec<String> {
    devices(b).into_iter().map(|d| d.name).collect()
}

fn notes(b: &mut Bench) -> String {
    b.status().notes.join("\n")
}

#[test]
fn a_rule_for_one_keyboard_works_for_that_one_only() {
    let mut b = Bench::with(RULES, look(&three()));
    stroke(&mut b, mark(PAD), "A");
    stroke(&mut b, mark(DESK), "A");
    stroke(&mut b, 0, "A");
    assert_eq!(b.typed(), "+C -C +D -D +D -D");
    let status = b.status();
    assert!(status.rules_off.is_empty() && status.notes.is_empty());
    let twin = |path| format!("Desk Keyboard ({:04X})", number_of(path));
    let all = [
        "Tiny Keypad".into(),
        twin(DESK),
        twin(TWIN),
        "All other keyboards".into(),
    ];
    assert_eq!(names(&mut b), all);
}

#[test]
fn a_keyboard_without_rules_is_not_touched() {
    let only = RULES.split("[[keyboard]]\nmatch = \"*\"").next().unwrap();
    let mut b = Bench::with(only, look(&three()));
    b.pc.key_from(mark(DESK), place("A"), true);
    assert_eq!(b.typed(), "+A", "at once, not by the loop");
    b.pc.key_from(mark(DESK), place("A"), false);
    b.typed();
    stroke(&mut b, mark(PAD), "A");
    assert_eq!(b.typed(), "+C -C");
    let states: Vec<_> = devices(&mut b).into_iter().map(|d| d.state).collect();
    use DeviceState::{Held, Untouched};
    assert_eq!(states, [Held, Untouched, Untouched, Untouched]);
}

#[test]
fn any_name_fits_a_pattern() {
    let patterns = [
        "Tiny Keypad".to_owned(),
        model(PAD).to_lowercase(),
        PAD.to_owned(),
    ];
    for pattern in patterns {
        let text = RULES.replace("\"*Keypad*\"", &format!("'{pattern}'"));
        let mut b = Bench::with(&text, look(&three()));
        stroke(&mut b, mark(PAD), "A");
        assert_eq!(b.typed(), "+C -C", "{pattern}");
    }
}

#[test]
fn one_number_for_two_is_not_sure_and_both_are_named() {
    let same = |path| (7, false, model(path));
    let drivers = Drivers {
        theirs: list(&[same(DESK), same(TWIN), (9, false, model(PAD))]),
        ..three()
    };
    let text = RULES.replace("*Keypad*", "*VID_046D*");
    let mut b = Bench::with(&text, look(&drivers));
    stroke(&mut b, 7 << 16, "A");
    assert_eq!(b.typed(), "+D -D", "the rule for all still applies");
    let status = b.status();
    assert_eq!(status.rules_off.len(), 1);
    assert!(status.rules_off[0].because.contains("same number"));
    let said = notes(&mut b);
    assert!(
        said.contains("not sure") && said.contains("VID_046D"),
        "{said}"
    );
    let not_sure = names(&mut b)
        .iter()
        .filter(|n| n.contains("not sure"))
        .count();
    assert_eq!(not_sure, 2);
}

#[test]
fn a_driver_that_marks_nothing_is_named_as_the_reason() {
    let none = list(&[(0, false, model(PAD)), (0, false, model(DESK))]);
    for (theirs, reason) in [
        (none, "licence"),
        (list(&[]), "licence"),
        (Theirs::Refused("access denied".into()), "access denied"),
        (Theirs::Answer(vec![1, 2, 3]), "does not understand"),
    ] {
        let mut b = Bench::with(RULES, look(&Drivers { theirs, ..three() }));
        stroke(&mut b, 0, "A");
        assert_eq!(b.typed(), "+D -D");
        assert!(notes(&mut b).contains(reason), "{}", notes(&mut b));
        let off = &b.status().rules_off;
        assert!(off[0].because.contains("marks no keyboard"));
        assert_eq!(names(&mut b), ["All keyboards"]);
    }
}

#[test]
fn a_map_of_the_driver_itself_is_said() {
    let theirs = list(&[(number_of(PAD), true, model(PAD))]);
    let mut b = Bench::with(RULES, look(&Drivers { theirs, ..three() }));
    let said = notes(&mut b);
    assert!(
        said.contains("kbdaddid itself") && said.contains("Tiny Keypad"),
        "{said}"
    );
}

#[test]
fn keyboards_come_and_go() {
    let mut b = Bench::with(RULES, Seen::default());
    assert_eq!(b.status().rules_off.len(), 1, "no driver yet");
    b.key("LShift", true);
    b.pc.front.drivers_say(look(&three()));
    b.turn();
    assert!(b.status().rules_off.is_empty(), "the driver came");
    assert!(b.pc.held().is_empty());
    b.typed();
    b.pc.key_from(mark(PAD), place("A"), true);
    b.pc.key_from(mark(DESK), place("X"), true);
    b.turn();
    assert_eq!(b.typed(), "+C +X");
    // Only the keypad is pulled out: what it held goes, X stays.
    let mut two = three();
    two.theirs = hashed(&[DESK, TWIN]);
    b.pc.front.drivers_say(look(&two));
    b.turn();
    assert_eq!(b.typed(), "-C");
    assert_eq!(b.pc.held(), [place("X")]);
    b.pc.key_from(mark(DESK), place("X"), false);
    b.turn();
    assert_eq!(b.typed(), "-X");
    // The same list again is no news.
    b.pc.key_from(mark(DESK), place("X"), true);
    b.pc.front.drivers_say(look(&two));
    b.turn();
    assert_eq!(b.typed(), "+X");
}

#[test]
fn a_key_typed_before_the_news_is_not_lost() {
    let mut b = Bench::with(RULES, look(&three()));
    b.pc.key_from(mark(PAD), place("A"), true);
    b.pc.key_from(mark(PAD), place("A"), false);
    b.pc.front.drivers_say(Seen::default());
    b.turn();
    assert_eq!(b.typed(), "+C -C");
}

#[test]
fn behind_a_lock_screen_all_keyboards_are_forgotten() {
    let mut b = Bench::with(RULES, look(&three()));
    b.pc.key_from(mark(PAD), place("A"), true);
    b.pc.key_from(mark(DESK), place("X"), true);
    b.turn();
    b.pc.lock(true);
    b.turn();
    b.pc.lock(false);
    b.turn();
    assert!(b.pc.held().is_empty() && b.board.held().is_empty());
    b.typed();
    stroke(&mut b, mark(PAD), "A");
    assert_eq!(b.typed(), "+C -C", "and its rules are back");
}

/// In the test Windows both can be there.
#[test]
fn our_driver_counts_for_the_keyboards_that_have_it() {
    let drivers = Drivers {
        ours: vec![(3, PAD.into()), (0, DESK.into())],
        ..three()
    };
    let mut b = Bench::with(RULES, look(&drivers));
    stroke(&mut b, 0x4B58_0003, "A");
    stroke(&mut b, mark(PAD), "A");
    stroke(&mut b, mark(TWIN), "A");
    assert_eq!(b.typed(), "+C -C +D -D +D -D");
    assert_eq!(names(&mut b).len(), 4, "each keyboard once");
}

/// A number of a program or of a keyboard that is not in the list means nothing.
#[test]
fn an_unknown_number_is_no_keyboard() {
    let mut b = Bench::with(RULES, Seen::default());
    for extra in [mark(PAD), 0x4B58_0001, 0xFF51_5700] {
        stroke(&mut b, extra, "A");
        assert_eq!(b.typed(), "+D -D");
    }
    assert_eq!(names(&mut b), ["All keyboards"]);
}

#[test]
fn a_condition_for_one_keyboard_is_off_without_a_driver() {
    let text = "version = 1\n[[keyboard]]\nmatch = \"*\"\n[keyboard.keys]\nB = \"D\"\n\
                [[keyboard.when]]\ndevice = \"*Keypad*\"\n[keyboard.when.keys]\nA = \"C\"\nX = \"C\"\n";
    let mut b = Bench::with(text, Seen::default());
    let off = b.status().rules_off;
    assert_eq!((off.len(), off[0].rules), (1, 2));
    assert_eq!(off[0].pattern, "*Keypad*");
    let mut b = Bench::with(text, look(&three()));
    assert!(b.status().rules_off.is_empty());
    stroke(&mut b, mark(PAD), "A");
    stroke(&mut b, mark(DESK), "A");
    assert_eq!(b.typed(), "+C -C +A -A");
}

/// The number is only 16 bits long, so another keyboard can have the same.
#[test]
fn a_keyboard_gets_its_name_only_if_model_and_number_lead_to_one() {
    let twin_of_pad = |model: &str| {
        let paths = (0u32..).map(|n| format!(r"HID\{model}\7&{n:X}&0&0000"));
        let mut same = paths.filter(|path| number_of(path) == number_of(PAD));
        same.next().unwrap()
    };
    let first_name = |other: &str| {
        let drivers = Drivers {
            theirs: hashed(&[PAD]),
            plugged: vec![plugged(other, "Other"), plugged(PAD, "Tiny Keypad")],
            ..Drivers::default()
        };
        look(&drivers).marked[0].names[0].clone()
    };
    let another_model = twin_of_pad("VID_046D&PID_C31C");
    assert_eq!(first_name(&another_model), "Tiny Keypad");
    let same_model = twin_of_pad("VID_04D9&PID_A02A");
    assert_eq!(first_name(&same_model), model(PAD), "it could be either");
}

/// A new keyboard types before its driver told keyrx its number.
#[test]
fn a_key_held_while_its_keyboard_joins_the_list_is_released() {
    let desk_only = Drivers {
        theirs: hashed(&[DESK]),
        ..three()
    };
    let rules = "version = 1\n[[keyboard]]\nmatch = \"*\"\n[keyboard.keys]\nCapsLock = \"LCtrl\"\n";
    for before in [look(&desk_only), Seen::default()] {
        for repeats in [false, true] {
            let mut b = Bench::with(rules, before.clone());
            b.pc.key_from(mark(PAD), place("CapsLock"), true);
            b.turn();
            b.pass(400_000);
            b.pc.front.drivers_say(look(&three()));
            b.turn();
            if repeats {
                b.pc.key_from(mark(PAD), place("CapsLock"), true);
                b.turn();
            }
            b.pc.key_from(mark(PAD), place("CapsLock"), false);
            b.turn();
            assert!(b.pc.held().is_empty(), "{:?}", b.pc.held());
            assert!(b.board.held().is_empty());
        }
    }
}

/// The watchdog could not release a key in front of an administrator's window,
/// and the next worker starts there.
#[test]
fn what_was_typed_just_before_it_is_given_back_is_not_lost() {
    let pc = Pc::default();
    pc.pass(10_000_000);
    let front = std::sync::Arc::clone(&pc.front);
    let board: &'static Board = Box::leak(Box::default());
    let mut os = Windows::new(pc.clone(), front, board, Seen::default());
    let id = os.keyboards().unwrap()[0].id;
    os.take(id).unwrap();
    for (key, down) in [("A", true), ("A", true), ("A", false), ("B", true)] {
        pc.key(place(key), down);
    }
    // The loop did not look yet, and the hook gave them to nobody.
    assert!(pc.typed().is_empty());
    let last: Vec<_> = os.let_go(id).into_iter().map(|(_, s)| s).collect();
    let key = |name, press| Signal::Key {
        key: Key::from_name(name).unwrap(),
        press,
    };
    assert_eq!(last, [key("A", true), key("A", false), key("B", true)]);
    pc.key(place("C"), true);
    assert_eq!(pc.typed(), [(place("C"), true)], "the next one passes");
}

#[test]
fn a_worker_that_starts_blind_keeps_what_is_owed() {
    let bench = || {
        let pc = Pc::default();
        pc.pass(10_000_000);
        let board: &'static Board = Box::leak(Box::default());
        let ctrl = place("LCtrl");
        board.note(ctrl, true);
        let down = [Press {
            place: ctrl,
            down: true,
        }];
        pc.clone().send(&down);
        (pc, board)
    };
    for (told, before) in [(true, true), (false, true), (true, false)] {
        let (pc, board) = bench();
        let comes_to_the_front = || match told {
            true => pc.elevated(true),
            false => pc.elevated_silently(true),
        };
        if before {
            comes_to_the_front();
        }
        let front = std::sync::Arc::clone(&pc.front);
        let mut os = Windows::new(pc.clone(), front, board, Seen::default());
        if !before {
            comes_to_the_front();
        }
        let mut turn = |pc: &Pc| {
            pc.pass(300_000);
            os.wait(None, &mut Vec::new()).unwrap();
            os.stuck()
        };
        assert_eq!(turn(&pc).len(), 1, "it says so");
        assert_eq!(pc.held(), [place("LCtrl")]);
        pc.elevated_silently(false);
        (0..3).for_each(|_| drop(turn(&pc)));
        assert!(pc.held().is_empty() && turn(&pc).is_empty());
    }
}
