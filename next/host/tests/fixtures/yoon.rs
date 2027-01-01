//! IME state and focus here are service notifications. No real IME or window
//! is opened. Each row leaves both hands up and the yoon toggle off.
use keyrx_host::in_front::{InputMethod, Seen};
use keyrx_host::orders::Order;

pub const PROFILE: &str = include_str!("../../../../examples/dvorak_jis_layers.toml");

pub fn ime(on: bool) -> Order {
    Order::InputMethod(InputMethod {
        on,
        language: "ja".into(),
    })
}

pub fn focus(name: &str, mut give: impl FnMut(Order)) {
    let (reply, answer) = std::sync::mpsc::channel();
    give(Order::App {
        now: Seen::Program(name.into()).into(),
        owner: 0,
        program: "synthetic".into(),
        reply,
    });
    answer.recv().unwrap().unwrap();
}

// Append a pending press with ">" without letting the service read it yet.
pub const CASES: &[(&str, &str, &str)] = &[
    ("ime_only", "on +G -G", "+K -K"),
    (
        "toggle_only",
        "off +Escape -Escape +G -G +Escape -Escape",
        "+K -K",
    ),
    (
        "five",
        "on +Escape -Escape +S -S +D -D +F -F +G -G +H -H +Escape -Escape",
        "+Y -Y +A -A +Y -Y +O -O +Y -Y +E -E +Y -Y +U -U +Y -Y +I -I",
    ),
    (
        "physical_k",
        "on +Escape -Escape +K -K +Escape -Escape",
        "+M -M",
    ),
    (
        "kyu",
        "on +Delete -Delete +Num9 -Num9 +G -G +Delete -Delete",
        "+K -K +Y -Y +U -U",
    ),
    (
        "toggle_off",
        "on +Delete -Delete +Delete -Delete +G -G",
        "+K -K",
    ),
    (
        "switch_before",
        "off +Escape -Escape on +G -G +Escape -Escape",
        "+Y -Y +U -U",
    ),
    (
        "switch_after",
        "off +Escape -Escape +G on -G +G -G +Escape -Escape",
        "+K -K +Y -Y +U -U",
    ),
    (
        "off_after",
        "on +Escape -Escape +G off -G +G -G +Escape -Escape",
        "+Y -Y +U -U +K -K",
    ),
    (
        "queued_press",
        "off +Escape -Escape >G on -G +Escape -Escape",
        "+Y -Y +U -U",
    ),
    (
        "focus_same",
        "on :a +Escape -Escape :b +G -G +Escape -Escape",
        "+Y -Y +U -U",
    ),
    (
        "focus_delayed",
        "on :a +Escape -Escape :b +G -G off +G -G +Escape -Escape",
        "+Y -Y +U -U +K -K",
    ),
    (
        "focus_before_on",
        "off :b +Escape -Escape :a on +G -G +Escape -Escape",
        "+Y -Y +U -U",
    ),
    (
        "shift",
        "on +Escape -Escape +N +G -G -N +G -G +Escape -Escape",
        "+LShift +K -K -LShift +Y -Y +U -U",
    ),
    (
        "ctrl",
        "on +Escape -Escape +F3 +G -G -F3 +G -G +Escape -Escape",
        "+LCtrl +K -K -LCtrl +Y -Y +U -U",
    ),
    (
        "alt",
        "on +Escape -Escape +F4 +G -G -F4 +G -G +Escape -Escape",
        "+LAlt +K -K -LAlt +Y -Y +U -U",
    ),
    (
        "meta",
        "on +Escape -Escape +F1 +G -G -F1 +G -G +Escape -Escape",
        "+LMeta +K -K -LMeta +Y -Y +U -U",
    ),
    (
        "layer",
        "on +Escape -Escape +M +G -G -M +G -G +Escape -Escape",
        "+LShift +Num1 -Num1 -LShift +Y -Y +U -U",
    ),
    (
        "layer_after",
        "on +Escape -Escape +G -G +M +G -G -M +Escape -Escape",
        "+Y -Y +U -U +LShift +Num1 -Num1 -LShift",
    ),
    (
        "rapid",
        "on +Escape -Escape +G -G +G -G +G -G +Escape -Escape",
        "+Y -Y +U -U +Y -Y +U -U +Y -Y +U -U",
    ),
];
