//! What single keys do, written the way a user would tell it.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::sync::Arc;

use keyrx_config::parse;
use keyrx_engine::{DeviceId, Emit, Engine, Key, Micros, Silent, KEY_NAMES};

struct Keyboard {
    engine: Engine,
    sent: Vec<Emit>,
}

fn keyboard(rules: &str) -> Keyboard {
    let text = format!("version = 1\n[[keyboard]]\nmatch = \"*\"\n[keyboard.keys]\n{rules}");
    let keymap = parse(&text).unwrap_or_else(|p| panic!("{p:?}\n{text}"));
    let mut engine = Engine::new(Arc::new(keymap));
    engine.attach(vec!["one".into()]);
    engine.attach(vec!["two".into()]);
    Keyboard {
        engine,
        sent: Vec::new(),
    }
}

impl Keyboard {
    fn on(&mut self, device: u16, at: Micros, key: &str, press: bool) {
        let key = Key::from_name(key).unwrap();
        let sent = &mut self.sent;
        self.engine
            .key(at, DeviceId(device), key, press, sent, &mut Silent);
    }

    /// `"0 +A, 50 -A"`: milliseconds, then down or up. Returns what was sent.
    fn types(&mut self, keys: &str) -> String {
        for event in keys.split(", ") {
            let (ms, key) = event.split_once(' ').unwrap();
            let at = ms.parse::<Micros>().unwrap() * 1000;
            self.on(0, at, key.get(1..).unwrap(), key.starts_with('+'));
        }
        self.sent()
    }

    fn sent(&mut self) -> String {
        let one = |e: Emit| {
            format!(
                "{}{}",
                if e.press { '+' } else { '-' },
                e.key.name().unwrap()
            )
        };
        let all: Vec<_> = self.sent.drain(..).map(one).collect();
        all.join(" ")
    }
}

const NAV: &str = "\n[[keyboard.when]]\nlayer = \"nav\"\n[keyboard.when.keys]\nH = \"Left\"\n";

#[test]
fn a_repeating_tap_hold_key_is_still_one_press() {
    let rule = "Space = { tap = \"Space\", hold = \"LCtrl\", after = 300 }";
    let mut k = keyboard(rule);
    assert_eq!(k.types("0 +Space, 250 +Space, 280 -Space"), "+Space -Space");
    assert_eq!(k.engine.held().count(), 0);
    // A key held from before repeats once: that is not typing.
    let mut k = keyboard(rule);
    assert_eq!(
        k.types("0 +A, 10 +Space, 20 +A, 30 -A, 40 -Space"),
        "+A -A +Space -Space"
    );
}

#[test]
fn a_layer_stays_on_until_the_last_key_lets_go() {
    let mut k = keyboard(&format!(
        "CapsLock = {{ layer = \"nav\" }}\nRAlt = {{ layer = \"nav\" }}\n{NAV}"
    ));
    let sent = k.types("0 +CapsLock, 10 +RAlt, 20 -CapsLock, 30 +H, 40 -H, 50 -RAlt, 60 +H, 70 -H");
    assert_eq!(sent, "+Left -Left +H -H");
}

#[test]
fn holding_a_layer_does_not_switch_off_a_toggled_one() {
    let mut k = keyboard(&format!(
        "F1 = {{ toggle = \"nav\" }}\nCapsLock = {{ layer = \"nav\" }}\n{NAV}"
    ));
    let sent = k.types("0 +F1, 5 -F1, 10 +CapsLock, 20 -CapsLock, 30 +H, 40 -H");
    assert_eq!(sent, "+Left -Left");
}

#[test]
fn keys_that_waited_are_judged_by_when_they_were_pressed() {
    // F decides slowly; Space reaches its own limit while waiting for F.
    let mut k = keyboard(&format!(
        "F = {{ tap = \"F\", hold = \"LShift\", after = 400, typing = \"ignored\" }}\n\
         Space = {{ tap = \"Space\", hold_layer = \"nav\", after = 100 }}\n{NAV}"
    ));
    let sent = k.types("0 +F, 10 +Space, 200 +H, 205 -Space, 300 -F, 400 -H");
    assert_eq!(sent, "+F -F +Left -Left");
}

#[test]
fn a_one_shot_that_ran_out_while_waiting_shifts_nothing() {
    let mut k = keyboard(
        "F = { tap = \"F\", hold = \"LCtrl\", after = 400, typing = \"ignored\" }\n\
         RShift = { once = \"RShift\", within = 50 }",
    );
    let sent = k.types("0 +F, 10 +RShift, 20 -RShift, 200 +H, 210 -H, 300 -F");
    assert_eq!(sent, "+F -F +RShift -RShift +H -H");
}

#[test]
fn a_one_shot_counts_for_a_key_pressed_in_time_however_late_it_is_decided() {
    let mut k = keyboard(
        "F = { tap = \"F\", hold = \"LCtrl\" }\nG = { tap = \"G\", hold = \"B\" }\n\
         RShift = { once = \"RShift\", within = 50 }",
    );
    let sent = k.types("0 +RShift, 10 -RShift, 50 +F, 150 -F");
    assert_eq!(sent, "+RShift +F -F -RShift");
    // Also if the key becomes a hold, for what was pressed in time behind it.
    let sent = k.types("1000 +RShift, 1010 -RShift, 1030 +F, 1050 +X, 1070 +Y, 1300 -F");
    assert_eq!(sent, "+RShift +LCtrl +X -RShift +Y -LCtrl");
    let sent = k.types("2000 -X, 2000 -Y, 2010 +RShift, 2020 -RShift, 2050 +G, 2300 -G");
    assert_eq!(sent, "-X -Y +RShift +B -RShift -B");
    // Pressed too late: nothing.
    let sent = k.types("3000 +RShift, 3010 -RShift, 3060 +F, 3100 -F");
    assert_eq!(sent, "+RShift -RShift +F -F");
    // Nothing was typed in time, so it ends with the wait.
    let sent = k.types("4000 +RShift, 4010 -RShift, 4030 +F, 4300 -F");
    assert_eq!(sent, "+RShift +LCtrl -RShift -LCtrl");
}

#[test]
fn thirty_two_events_wait_and_one_more_decides() {
    let mut k =
        keyboard("F = { tap = \"F\", hold = \"LCtrl\", after = 9000, typing = \"ignored\" }");
    k.types("0 +F");
    for at in 1..=16 {
        k.on(0, at * 10_000, "A", true);
        k.on(0, at * 10_000 + 5_000, "A", false);
    }
    assert_eq!(k.sent(), "", "32 events wait");
    assert_eq!(
        k.types("500 +B"),
        format!("+LCtrl{} +B", " +A -A".repeat(16)),
        "nothing is lost"
    );
}

#[test]
fn thirty_two_presses_wait_and_one_more_decides() {
    let mut k = keyboard("F = { tap = \"F\", hold = \"LCtrl\", after = 9000 }");
    k.types("0 +F");
    let others = KEY_NAMES.iter().filter(|(_, name)| *name != "F");
    for (at, (_, name)) in (1..=32).zip(others) {
        k.on(0, at * 1_000, name, true);
    }
    assert_eq!(k.sent(), "", "32 presses wait");
    let sent = k.types("50 +Space");
    assert!(sent.starts_with("+LCtrl +A"), "{sent}");
    assert!(sent.ends_with(" +Space"), "{sent}");
}

#[test]
fn unplugging_lets_go_of_everything() {
    let mut k = keyboard(&format!(
        "CapsLock = {{ layer = \"nav\" }}\nRShift = {{ once = \"RShift\" }}\n{NAV}"
    ));
    assert_eq!(
        k.types("0 +CapsLock, 10 +A, 20 +RShift, 30 -RShift"),
        "+A +RShift"
    );
    let sent = &mut k.sent;
    k.engine.detach(40_000, DeviceId(0), sent, &mut Silent);
    assert_eq!(k.sent(), "-A -RShift");
    k.on(1, 50_000, "H", true);
    assert_eq!(k.sent(), "+H", "the layer went with its key");
}

#[test]
fn keyboards_due_together_go_in_the_order_they_were_pressed() {
    let mut k =
        keyboard("F = { tap = \"F\", hold = \"LCtrl\" }\nJ = { tap = \"J\", hold = \"LShift\" }");
    k.on(1, 0, "J", true);
    k.on(0, 0, "F", true);
    k.engine.advance(300_000, &mut k.sent, &mut Silent);
    assert_eq!(k.sent(), "+LShift +LCtrl");
}

#[test]
fn a_layer_key_on_one_keyboard_is_for_a_key_on_the_other() {
    let rules = format!("Space = {{ tap = \"Space\", hold_layer = \"nav\" }}\n{NAV}");
    let mut k = keyboard(&rules);
    k.on(0, 0, "Space", true);
    k.on(1, 50_000, "H", true);
    assert_eq!(k.sent(), "", "H waits");
    k.on(1, 90_000, "H", false);
    assert_eq!(k.sent(), "+Left -Left");
    k.on(0, 300_000, "Space", false);
    // The one that is waited for is unplugged: H is typed at once.
    k.on(0, 400_000, "Space", true);
    k.on(1, 410_000, "H", true);
    k.engine
        .detach(420_000, DeviceId(0), &mut k.sent, &mut Silent);
    assert_eq!(k.sent(), "+H");
    k.on(1, 430_000, "H", false);
    assert_eq!(k.sent(), "-H");
    // The one that waits is unplugged: nothing of it is typed.
    let mut k = keyboard(&rules);
    k.on(0, 0, "Space", true);
    k.on(1, 10_000, "H", true);
    k.engine
        .detach(20_000, DeviceId(1), &mut k.sent, &mut Silent);
    k.on(0, 30_000, "Space", false);
    assert_eq!(k.sent(), "+Space -Space");
    assert!(k.engine.at_rest());
}

#[test]
fn a_key_held_since_before_the_start_can_be_released_once() {
    let mut k = keyboard("Q = \"A\"");
    assert_eq!(k.types("0 -B"), "-B");
    assert_eq!(k.types("10 +Q, 20 -A, 30 -Q"), "+A -A", "Q still held A");
}

#[test]
fn time_never_runs_backwards_or_out() {
    let rule = "F = { tap = \"F\", hold = \"LCtrl\" }";
    let mut k = keyboard(rule);
    assert_eq!(k.types("500 +F, 400 -F"), "+F -F");
    let mut k = keyboard(rule);
    k.on(0, Micros::MAX - 5, "F", true);
    k.engine.advance(Micros::MAX, &mut k.sent, &mut Silent);
    assert_eq!(k.sent(), "+LCtrl", "and it ends");
}

#[test]
fn the_input_method_changes_only_what_comes_after() {
    let mut k = keyboard(
        "F = { tap = \"F\", hold = \"LCtrl\" }\n\
         [[keyboard.when]]\nime = true\n[keyboard.when.keys]\nH = \"Left\"\n",
    );
    k.types("0 +F, 50 +H");
    // F was a hold at 200 ms, and H was typed then.
    let sent = &mut k.sent;
    k.engine.set_ime(300_000, true, "ja", sent, &mut Silent);
    assert_eq!(
        k.types("310 -H, 320 -F, 330 +H"),
        "+LCtrl +H -H -LCtrl +Left"
    );
}

#[test]
fn a_hold_that_types_uses_up_a_one_shot() {
    let mut k = keyboard("A = { once = \"LShift\" }\nF = { tap = \"F\", hold = \"B\" }");
    let sent = k.types("0 +A, 10 -A, 20 +F, 400 -F, 500 +X, 510 -X");
    assert_eq!(sent, "+LShift +B -LShift -B +X -X");
    // The same while the one-shot key is still down: then it is a plain Shift.
    let sent = k.types("1000 +A, 1020 +F, 1400 -F, 1500 -A, 1600 +X");
    assert_eq!(sent, "+LShift +B -B -LShift +X");
}

#[test]
fn a_one_shot_is_for_the_next_key_on_any_keyboard() {
    let mut k = keyboard("A = { once = \"LShift\" }");
    assert_eq!(k.types("0 +A, 10 -A"), "+LShift");
    k.on(1, 20_000, "X", true);
    assert_eq!(k.sent(), "+X -LShift");
    // The next key of the first keyboard gets nothing.
    assert_eq!(k.types("30 +Y"), "+Y");
    // Held while the other keyboard types, it is an ordinary Shift.
    assert_eq!(k.types("40 +A"), "+LShift");
    k.on(1, 50_000, "Z", true);
    assert_eq!(k.types("60 -A, 70 +W"), "+Z -LShift +W");
}

#[test]
fn a_one_shot_key_pressed_again_is_an_ordinary_modifier() {
    let rule = "A = { once = \"LShift\" }";
    // Tapped again: taken back. The modifier is down until the finger goes up.
    let mut k = keyboard(rule);
    let sent = k.types("0 +A, 10 -A, 50 +A, 60 -A, 100 +X");
    assert_eq!(sent, "+LShift -LShift +X");
    // Held the second time: Shift for every key typed meanwhile.
    let mut k = keyboard(rule);
    let sent = k.types("0 +A, 10 -A, 50 +A, 300 +X, 310 +Y, 320 -A, 330 +Z");
    assert_eq!(sent, "+LShift +X +Y -LShift +Z");
}

#[test]
fn a_one_shot_key_held_for_long_leaves_nothing_behind() {
    // Shift and a mouse click, say: nothing is typed.
    let mut k = keyboard("A = { once = \"LShift\" }");
    let sent = k.types("0 +A, 199 -A, 250 +X, 1000 +A, 1200 -A, 1250 +Y");
    assert_eq!(sent, "+LShift +X -LShift +LShift -LShift +Y");
    let mut k = keyboard("A = { once = \"LShift\", after = 500 }");
    let sent = k.types("0 +A, 499 -A, 550 +X");
    assert_eq!(sent, "+LShift +X -LShift");
}

#[test]
fn another_one_shot_on_the_same_key_begins() {
    let mut k = keyboard(&format!(
        "A = {{ once = \"LShift\" }}\nTab = {{ toggle = \"nav\" }}\n{NAV}A = {{ once = \"LCtrl\" }}"
    ));
    let sent = k.types("0 +A, 10 -A, 20 +Tab, 30 -Tab, 40 +A, 50 -A, 60 +X");
    assert_eq!(sent, "+LShift -LShift +LCtrl +X -LCtrl");
}

#[test]
fn rolling_off_shift_onto_a_waiting_key_keeps_the_capital() {
    let mut k = keyboard("F = { tap = \"F\", hold = \"LCtrl\" }");
    let sent = k.types("0 +LShift, 50 +F, 80 -LShift, 100 -F");
    assert_eq!(sent, "+LShift +F -F -LShift");
    // Shift up again before the second F: that one is small.
    let sent = k.types("1000 +LShift, 1050 +F, 1080 -LShift, 1085 +X, 1100 -F, 1110 -X");
    assert_eq!(sent, "+LShift +F -F -LShift +X -X");
    // F is a hold: both are down for a moment, in the order they were pressed.
    let sent = k.types("2000 +LShift, 2050 +F, 2080 -LShift, 2400 -F");
    assert_eq!(sent, "+LShift +LCtrl -LShift -LCtrl");
}

#[test]
fn rolling_off_a_layer_key_onto_a_waiting_key_keeps_the_layer() {
    let mut k = keyboard(&format!(
        "CapsLock = {{ layer = \"nav\" }}\nF = {{ tap = \"F\", hold = \"LCtrl\" }}\n{NAV}"
    ));
    // H was pressed while CapsLock was down, J after.
    let sent = k.types("0 +CapsLock, 10 +F, 20 +H, 30 -CapsLock, 40 +J, 50 -F, 60 -H, 70 -J");
    assert_eq!(sent, "+F -F +Left +J -Left -J");
}

#[test]
fn a_plain_key_is_released_at_once_while_another_waits() {
    let mut k = keyboard("F = { tap = \"F\", hold = \"LCtrl\" }");
    assert_eq!(k.types("0 +A, 10 +LShift, 20 +F, 30 -LShift"), "+A +LShift");
    assert_eq!(k.types("40 -A"), "-A", "it does not wait behind Shift");
    // A stray second release changes nothing.
    assert_eq!(k.types("45 -LShift, 50 -F"), "+F -F -LShift -LShift");
    assert_eq!(k.engine.held().count(), 0);
}

#[test]
fn unplugging_ends_a_release_that_waits() {
    let mut k = keyboard("F = { tap = \"F\", hold = \"LCtrl\" }");
    k.types("0 +LShift, 10 +F, 20 -LShift");
    k.engine
        .detach(30_000, DeviceId(0), &mut k.sent, &mut Silent);
    assert_eq!(k.sent(), "-LShift");
    assert!(k.engine.at_rest());
}

#[test]
fn a_tap_types_its_letter_although_another_key_holds_it() {
    let mut k = keyboard(
        "F = { tap = \"E\", hold = \"LCtrl\" }\nG = { type = [\"T\", \"E\"] }\nQ = \"E\"\n\
         J = { type = [\"LShift\"] }",
    );
    // E is still down when the macro types T E: the computer sees E go up and
    // down again, and it stays down for the first key.
    let sent = k.types("0 +E, 10 +G, 20 -G, 30 -E");
    assert_eq!(sent, "+E +T -T -E +E -E");
    let sent = k.types("100 +E, 110 +F, 120 -F, 130 -E");
    assert_eq!(sent, "+E -E +E -E");
    // Two keys that hold one output are still one: a game would see it flicker.
    assert_eq!(k.types("200 +E, 210 +Q, 220 -E, 230 -Q"), "+E -E");
    // A modifier that is down does its work already.
    assert_eq!(
        k.types("300 +LShift, 310 +J, 320 -J, 330 -LShift"),
        "+LShift -LShift"
    );
}
