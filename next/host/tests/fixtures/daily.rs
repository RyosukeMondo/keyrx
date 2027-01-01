//! A shared input script and independent expected output for both host adapters.
//! Use `+` and `-` for key edges, `=` for a hardware repeat and `@` for a delay in ms.
//! Exclamation marks suspend and resume the remapper while a key is down.
pub const PROFILE: &str = include_str!("daily.toml");

pub struct Case {
    pub name: &'static str,
    pub input: &'static str,
    pub linux: &'static str,
    pub windows: &'static str,
}

const fn same(name: &'static str, input: &'static str, output: &'static str) -> Case {
    Case {
        name,
        input,
        linux: output,
        windows: output,
    }
}

pub const CASES: &[Case] = &[
    same("assign", "+A -A +C -C", "+B -B +C -C"),
    same(
        "rapid",
        "+A -A +A -A +A -A +A -A +A -A",
        "+B -B +B -B +B -B +B -B +B -B",
    ),
    same(
        "caps_copy",
        "+CapsLock +C -C -CapsLock",
        "+LCtrl +C -C -LCtrl",
    ),
    same(
        "ctrl_shift",
        "+LCtrl +LShift +C -C -LShift -LCtrl",
        "+LCtrl +LShift +C -C -LShift -LCtrl",
    ),
    same("right_ctrl", "+RCtrl +C -C -RCtrl", "+RCtrl +C -C -RCtrl"),
    same("alt", "+LAlt +C -C -LAlt", "+LAlt +C -C -LAlt"),
    same(
        "right_shift",
        "+RShift +C -C -RShift",
        "+RShift +C -C -RShift",
    ),
    same("meta", "+LMeta +C -C -LMeta", "+LMeta +C -C -LMeta"),
    same(
        "shared_ctrl",
        "+CapsLock +LCtrl -CapsLock +C -C -LCtrl",
        "+LCtrl +C -C -LCtrl",
    ),
    same("chord", "+D @12 +F -F -D", "+Tab -Tab"),
    same("reverse_chord", "+F @12 +D -F -D", "+Tab -Tab"),
    same("outside_chord", "+D @140 +F @140 -D -F", "+D +F -D -F"),
    same("pending_second", "+D @140 +F -D -F", "+D -D +F -F"),
    same("short_chord", "+J +K -K -J", "+Escape -Escape"),
    same("long_chord", "+J +K +L -J -L -K", "+Enter -Enter"),
    same("tap", "+Space @35 -Space", "+Space -Space"),
    same("hold", "+Space @280 -Space", "+LCtrl -LCtrl"),
    same(
        "hold_copy",
        "+Space @280 +C -C -Space",
        "+LCtrl +C -C -LCtrl",
    ),
    same(
        "tap_twice",
        "+Space -Space +Space -Space",
        "+Space -Space +Space -Space",
    ),
    same("layer_tap", "+M -M", "+Backspace -Backspace"),
    same("layer_release", "+M +H -H -M +H -H", "+Left -Left +H -H"),
    same(
        "layer_shift_tap",
        "+M +N -N -M",
        "+LShift +Comma -Comma -LShift",
    ),
    same(
        "layer_shift",
        "+M +N +U -U -N -M",
        "+LShift +Slash -Slash -LShift",
    ),
    same(
        "shift_layer",
        "+N +M +U -U -M -N",
        "+LShift +Slash -Slash -LShift",
    ),
    same(
        "layer_ctrl",
        "+M +F3 +U -U -F3 -M",
        "+LCtrl +Slash -Slash -LCtrl",
    ),
    same(
        "layer_alt",
        "+M +F4 +U -U -F4 -M",
        "+LAlt +Slash -Slash -LAlt",
    ),
    same(
        "pause_held",
        "+CapsLock @40 !pause -CapsLock !resume +A -A",
        "+LCtrl -LCtrl +B -B",
    ),
    same("after_pause", "+C -C +A -A", "+C -C +B -B"),
    // Linux desktops generate named-key repeats. Windows repeats the mapped key.
    Case {
        name: "hardware_repeat",
        input: "+A @300 =A =A -A",
        linux: "+B -B",
        windows: "+B +B +B -B",
    },
    // The default Windows test layout implements AltGr with an extra Ctrl.
    Case {
        name: "altgr",
        input: "+RAlt -RAlt",
        linux: "+RAlt -RAlt",
        windows: "+LCtrl +RAlt -LCtrl -RAlt",
    },
];

// A borrowed Ctrl or Alt must be released before restoring Shift or typing
// the next unmodified letter, even while the first letter is still held.
pub const EXCHANGE_PROFILE: &str = r#"version = 1
[[keyboard]]
match = "*"
exact_modifiers = true
[keyboard.keys]
E = "!Shift+LCtrl+C"
R = "!Shift+LAlt+V"
T = "!Shift+Z"
"#;

pub const EXCHANGES: &[Case] = &[
    same(
        "ctrl_release",
        "+LShift +E -E -LShift",
        "+LShift -LShift +LCtrl +C -C -LCtrl +LShift -LShift",
    ),
    same(
        "alt_release",
        "+LShift +R -R -LShift",
        "+LShift -LShift +LAlt +V -V -LAlt +LShift -LShift",
    ),
    same(
        "ctrl_overlap",
        "+LShift +E +T -T -E -LShift",
        "+LShift -LShift +LCtrl +C -LCtrl +Z -Z -C +LShift -LShift",
    ),
    same(
        "alt_overlap",
        "+LShift +R +T -T -R -LShift",
        "+LShift -LShift +LAlt +V -LAlt +Z -Z -V +LShift -LShift",
    ),
    same(
        "ctrl_alt",
        "+LShift +E +R -E -R -LShift",
        "+LShift -LShift +LCtrl +C -LCtrl +LAlt +V -C -V -LAlt +LShift -LShift",
    ),
    same(
        "ctrl_plain",
        "+LShift +E +B -B -E -LShift",
        "+LShift -LShift +LCtrl +C -LCtrl +LShift +B -B -C -LShift",
    ),
    same(
        "alt_plain",
        "+LShift +R +B -B -R -LShift",
        "+LShift -LShift +LAlt +V -LAlt +LShift +B -B -V -LShift",
    ),
    same("ctrl_no_shift", "+E -E +B -B", "+LCtrl +C -C -LCtrl +B -B"),
];
