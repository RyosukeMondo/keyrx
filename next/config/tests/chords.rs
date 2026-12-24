//! Keys pressed together: `"J+K" = "Escape"`.

mod common;

use common::{keyboard, Keyboard, NAV};
use keyrx_engine::{DeviceId, Silent};

const CHORDS: &str = "\"J+K\" = \"Escape\"\n\"J+K+L\" = \"Enter\"\n\"D+F\" = \"Tab\"\n";

fn chords() -> Keyboard {
    keyboard(CHORDS)
}

#[test]
fn keys_pressed_together_are_one_key() {
    // D+F is complete at once; the order of the keys does not matter.
    assert_eq!(chords().types("0 +F, 20 +D"), "+Tab");
    // It ends with the first key that is released, and the other does nothing.
    let mut k = chords();
    k.types("0 +F, 20 +D");
    assert_eq!(k.types("500 -F"), "-Tab");
    assert_eq!(k.types("600 -D"), "");
    assert_eq!(k.engine.held().count(), 0);
}

#[test]
fn a_longer_chord_comes_first() {
    assert_eq!(chords().types("0 +J, 20 +K, 40 +L"), "+Enter");
    // Two keys wait for the third until the time is over ...
    let mut k = chords();
    assert_eq!(k.types("0 +J, 20 +K"), "");
    k.engine.advance(50_000, &mut k.sent, &mut Silent);
    assert_eq!(k.sent(), "+Escape");
    // ... or one of them is released, or a key comes that does not fit.
    assert_eq!(chords().types("0 +J, 20 +K, 30 -K"), "+Escape -Escape");
    assert_eq!(chords().types("0 +J, 20 +K, 30 +A"), "+Escape +A");
}

#[test]
fn keys_that_are_no_chord_come_out_in_order() {
    let mut k = chords();
    assert_eq!(k.types("0 +J, 49 -J"), "+J -J");
    assert_eq!(k.types("100 +J, 150 +K, 210 -J, 220 -K"), "+J +K -J -K");
    assert_eq!(k.types("300 +J, 310 +A, 320 -A, 330 -J"), "+J +A -A -J");
    // K does not begin what J ended: K+L is no chord, D+F is.
    assert_eq!(k.types("400 +K, 410 +D, 420 +F"), "+K +Tab");
}

#[test]
fn a_member_that_is_a_tap_hold_key_counts_from_its_real_press() {
    let rules = format!("F = {{ tap = \"F\", hold = \"LCtrl\", after = 100 }}\n{CHORDS}");
    let mut k = keyboard(&rules);
    assert_eq!(k.types("0 +F, 20 +D, 40 -D, 50 -F"), "+Tab -Tab");
    k.types("100 +F");
    k.engine.advance(199_000, &mut k.sent, &mut Silent);
    assert_eq!(k.sent(), "", "neither a chord nor a hold yet");
    k.engine.advance(200_000, &mut k.sent, &mut Silent);
    assert_eq!(
        k.sent(),
        "+LCtrl",
        "100 ms after it was pressed, not after the wait"
    );
    k.types("210 -F");
    // A chord waits behind an undecided key and is still one.
    let sent = k.types("300 +F, 360 +J, 370 +K, 380 -J, 390 -K, 395 -F");
    assert_eq!(sent, "+LCtrl +Escape -Escape -LCtrl");
}

#[test]
fn a_chord_can_hold_a_layer_and_belongs_to_one() {
    let mut k = keyboard(&format!(
        "\"D+F\" = {{ layer = \"nav\" }}\n{NAV}\"J+K\" = \"Escape\"\n"
    ));
    let sent = k.types("0 +D, 10 +F, 100 +H, 110 -H, 200 +J, 210 +K, 220 -K, 230 -J");
    assert_eq!(sent, "+Left -Left +Escape -Escape");
    // Without the layer J waits for nobody.
    assert_eq!(k.types("300 -D, 310 +J"), "+J");
    // The release of D ended the layer although F is still down.
    assert_eq!(k.types("400 +H"), "+H");
}

#[test]
fn a_chord_is_made_on_one_keyboard() {
    let mut k = chords();
    k.on(0, 0, "D", true);
    k.on(1, 10_000, "F", true);
    k.engine.advance(100_000, &mut k.sent, &mut Silent);
    assert_eq!(k.sent(), "+D +F");
    k.on(0, 110_000, "D", false);
    k.on(0, 200_000, "D", true);
    k.on(0, 210_000, "F", true);
    k.engine
        .detach(220_000, DeviceId(0), &mut k.sent, &mut Silent);
    assert_eq!(k.sent(), "-D +Tab -Tab");
}

#[test]
fn modifiers_count_for_a_chord_like_for_a_key() {
    let mut k = keyboard(&format!("A = {{ once = \"LShift\" }}\n{CHORDS}"));
    assert_eq!(
        k.types("0 +RShift, 10 +D, 15 -RShift, 20 +F"),
        "+RShift +Tab -RShift"
    );
    k.types("30 -D, 40 -F");
    assert_eq!(
        k.types("100 +A, 110 -A, 120 +D, 130 +F"),
        "+LShift +Tab -LShift"
    );
}

#[test]
fn a_key_of_another_keyboard_ends_the_wait() {
    let mut k = keyboard("\"J+K+L\" = \"Escape\"");
    k.on(0, 0, "J", true);
    assert_eq!(k.sent(), "", "K and L could follow");
    k.on(1, 10_000, "K", true);
    // K of the other keyboard waits for a chord of its own.
    assert_eq!(k.sent(), "+J");
    k.engine
        .advance(100_000, &mut k.sent, &mut keyrx_engine::Silent);
    assert_eq!(k.sent(), "+K");
}
