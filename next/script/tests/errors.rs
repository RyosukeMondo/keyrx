//! Every mistake has its line and one sentence that says what to do.
#![allow(clippy::unwrap_used)]

mod common;

use common::with;

/// A wrong script and exactly what is said about it.
const WRONG: &[(&str, &str)] = &[
    // Keys and layers.
    (
        "device_start(\"*\");\nmap(\"CapsLok\", \"VK_Escape\");\ndevice_end();",
        "main.rhai:2: there is no key \"CapsLok\"; did you mean \"CapsLock\"?",
    ),
    (
        "device_start(\"*\");\n\nmap(\"A\", \"VK_Escpae\");",
        "main.rhai:3: there is no key \"VK_Escpae\"; did you mean \"VK_Escape\"?",
    ),
    (
        "device_start(\"*\");\nmap(\"Hyper\", \"VK_A\");",
        "main.rhai:2: there is no key \"Hyper\"",
    ),
    (
        "device_start(\"*\");\nmap(\"A\", \"Escape\");",
        "main.rhai:2: write \"VK_Escape\" for a key to send, not \"Escape\"",
    ),
    (
        "device_start(\"*\");\nmap(\"A\", \"nav\");",
        "main.rhai:2: \"nav\" is not something a key can do; write VK_ and a key (\"VK_Escape\"), \
         a layer from \"MD_00\" to \"MD_FE\", or a lock from \"LK_00\" to \"LK_FE\"",
    ),
    (
        "device_start(\"*\");\nmap(\"MD_00\", \"VK_A\");",
        "main.rhai:2: \"MD_00\" is a layer, not a key to press; name the key first, such as \
         \"CapsLock\"",
    ),
    (
        "device_start(\"*\");\nmap(\"A\", \"MD_FF\");",
        "main.rhai:2: \"MD_FF\" does not exist; after MD_ comes a number from 00 to FE \
         (hexadecimal)",
    ),
    (
        "device_start(\"*\");\nmap(\"A\", \"LK_nav\");",
        "main.rhai:2: \"LK_nav\" does not exist; after LK_ comes a number from 00 to FE \
         (hexadecimal)",
    ),
    (
        "device_start(\"*\");\nmap(\"A\", \"MD_LShift\");",
        "main.rhai:2: \"MD_LShift\" does not exist; write \"VK_LShift\" for the key, or a layer \
         from \"MD_00\" to \"MD_FE\"",
    ),
    (
        "device_start(\"*\");\nmap(A, \"VK_B\");",
        "main.rhai:2: A needs quotes around it: \"A\" is a text, not a variable",
    ),
    (
        "device_start(\"*\");\nmap(\"A\", \"VK_B\");\nmap(\"C\", \"VK_D\");\nmap(\"A\", \"VK_E\");",
        "main.rhai:4: A already has a rule in this block (line 2); remove one of the two",
    ),
    // Functions.
    (
        "device_start(\"*\");\ntap_hld(\"A\", \"VK_A\", \"MD_00\", 200);",
        "main.rhai:2: there is no function tap_hld(); did you mean tap_hold()?",
    ),
    (
        "fn arrows(k) { }\narows(1);",
        "main.rhai:2: there is no function arows(); did you mean arrows()?",
    ),
    (
        "fn arrows(k) { }\narrows();",
        "main.rhai:2: the function arrows() of this script does not take 0 values",
    ),
    (
        "device_start(\"*\");\ntap_hold(\"A\", \"VK_A\");",
        "main.rhai:2: tap_hold(key, tap, hold, milliseconds, options) takes 3 to 5 values in \
         its brackets, not 2",
    ),
    (
        "device_start(\"*\");\nhold_only(\"A\");",
        "main.rhai:2: hold_only(key, hold, milliseconds) takes 2 or 3 values in its brackets, \
         not 1",
    ),
    (
        "device_start(\"*\");\ntap_hold(\"A\", \"VK_A\", \"MD_00\", \"200\");",
        "main.rhai:2: in tap_hold(key, tap, hold, milliseconds, options), \"milliseconds\" is a whole \
         number, not a text",
    ),
    (
        "device_start(\"*\");\nsequence(\"A\", \"VK_B\");",
        "main.rhai:2: in sequence(key, keys), \"keys\" is a list such as [\"VK_A\", \"VK_B\"], \
         not a text",
    ),
    (
        "device_start(\"*\");\ntap_hold(\"A\", \"VK_A\", \"MD_00\", 0);",
        "main.rhai:2: the time of tap_hold() is in milliseconds, 1 to 65535, not 0",
    ),
    (
        "device_start(\"*\");\none_shot(\"A\", \"VK_LShift\", 70000);",
        "main.rhai:2: the time of one_shot() is in milliseconds, 0 (no limit) to 65535, not 70000",
    ),
    (
        "device_start(\"*\");\none_shot(\"A\", \"VK_B\");",
        "main.rhai:2: one_shot() works with Shift, Ctrl, Alt and Meta, such as \"VK_LShift\", not \
         with B",
    ),
    (
        "device_start(\"*\");\ntap_hold_timeout_only(\"A\", \"VK_A\", \"MD_00\", 200);",
        "main.rhai:2: tap_hold_timeout_only() can only hold a key such as \"VK_LCtrl\", not the \
         layer \"MD_00\"; use tap_hold() for a layer",
    ),
    (
        "device_start(\"*\");\ntap_hold(\"A\", \"VK_A\", \"LK_00\", 200);",
        "main.rhai:2: tap_hold() can hold a key (\"VK_LCtrl\") or a layer (\"MD_00\"), not the \
         lock \"LK_00\"; use map() for a lock",
    ),
    (
        "device_start(\"*\");\nsequence(\"A\", []);",
        "main.rhai:2: sequence() types 1 to 8 keys, not 0",
    ),
    (
        "device_start(\"*\");\nsequence(\"A\", [\"VK_B\", 3]);",
        "main.rhai:2: sequence() takes a list of keys in quotes, not a number",
    ),
    // Blocks.
    (
        "map(\"A\", \"VK_B\");",
        "main.rhai:1: map() must stand between device_start() and device_end(), which say for \
         which keyboards it is",
    ),
    (
        "\ndevice_start(\"*\");\nmap(\"A\", \"VK_B\");\n\n",
        "main.rhai:2: this device_start is never closed; add device_end() after its last rule",
    ),
    (
        "device_start(\"*\");\nwhen_start(\"MD_00\");\nmap(\"A\", \"VK_B\");\n\ndevice_end();",
        "main.rhai:2: this when_start is never closed; add when_end() before the device_end in \
         line 5",
    ),
    (
        "device_start(\"*\");\nwhen_not_start(\"MD_00\");\nmap(\"A\", \"VK_B\");",
        "main.rhai:2: this when_not_start is never closed; add when_not_end()",
    ),
    (
        "device_start(\"*\");\nwhen_start(\"MD_00\");\nwhen_start(\"MD_01\");\nwhen_end();",
        "main.rhai:2: this when_start is still open when line 3 starts another; add when_end() \
         before that, or ask for both at once: when_start([\"MD_00\", \"LK_00\"])",
    ),
    (
        "device_start(\"*\");\nwhen_end();",
        "main.rhai:2: there is no when_start() that this when_end() could close",
    ),
    (
        "device_end();",
        "main.rhai:1: there is no device_start() that this device_end() could close",
    ),
    (
        "device_start(\"Kbd\");\ndevice_end();\ndevice_start(\"kbd\");",
        "main.rhai:3: device_start(\"kbd\") is already in line 1, and a keyboard only uses the \
         first; put the rules in that block",
    ),
    (
        "device_start(\"*\");\nwhen_start(\"nav\");",
        "main.rhai:2: \"nav\" is not a condition; write a layer (\"MD_00\"), a lock (\"LK_00\"), \
         \"IME\", a language (\"LANG_ja\"), an application (\"APP_firefox*\"), or a \
         modifier that is held (\"HELD_Shift\")",
    ),
    // The language.
    (
        "device_start(\"*\")\nmap(\"A\", \"VK_B\");",
        "main.rhai:2: \";\" is missing to terminate this statement",
    ),
    (
        "device_start(\"*\");\nfor k in [\"A\"] {\nmap(k, \"VK_B\");\ndevice_end();",
        "main.rhai:4: \"}\" is missing to terminate this block",
    ),
    (
        "device_start(\"*\");\nmap(\"A, \"VK_B\");\n",
        "main.rhai:2: \",\" is missing to separate the arguments to function call 'map'",
    ),
    (
        "let n = 1;\nfn f() { n + 1 }\nf();",
        "main.rhai:2: there is no variable \"n\" in this function; a function only sees its own \
         parameters and variables, so hand it over as a parameter",
    ),
    (
        "let a = [1];\na[1];",
        "main.rhai:2: there is no entry 1 in a list of 1; the first one has the number 0",
    ),
    (
        "const A = 1;\nA = 2;",
        "main.rhai:2: \"A\" is a constant and cannot change; use let instead of const",
    ),
    (
        "let a = 1 + #{};",
        "main.rhai:1: \"+\" does not work with a number and an object map",
    ),
    ("\nthrow \"no numpad\";", "main.rhai:2: no numpad"),
    // Other files.
    (
        "device_start(\"*\");\nload(\"wrong.rhai\");",
        "wrong.rhai:3: there is no key \"VK_Lefft\"; did you mean \"VK_Left\"?",
    ),
    (
        "\nload(\"grammar.rhai\");",
        "grammar.rhai:2: \";\" is missing to terminate this statement",
    ),
    (
        "\nload(\"nowhere.rhai\");",
        "main.rhai:2: there is no file \"nowhere.rhai\"",
    ),
    (
        "\nload(\"open.rhai\");\n",
        "open.rhai:2: this device_start is never closed; add device_end() after its last rule",
    ),
    (
        "device_start(\"*\");\nimport \"keys\" as keys;\n\nkeys::arrow(\"H\", \"VK_Lefft\");",
        "keys.rhai:2: there is no key \"VK_Lefft\"; did you mean \"VK_Left\"?",
    ),
];

const FILES: &[(&str, &str)] = &[
    ("wrong.rhai", "// one\n\nmap(\"H\", \"VK_Lefft\");"),
    ("grammar.rhai", "let a = 1\nlet b = 2;"),
    ("open.rhai", "\ndevice_start(\"*\");"),
    ("keys.rhai", "fn arrow(key, to) {\nmap(key, to);\n}"),
];

#[test]
fn every_mistake_is_explained() {
    let mut different = Vec::new();
    for (script, wanted) in WRONG {
        let got = with(script, FILES).map_or_else(|p| p.to_string(), |_| "accepted".into());
        if got != *wanted {
            different.push(format!("\n  want {wanted}\n  got  {got}"));
        }
    }
    assert!(different.is_empty(), "{}", different.concat());
    assert!(WRONG.len() >= 25);
}
