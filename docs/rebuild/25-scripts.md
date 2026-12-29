# Scripts: configuration for experts

Status: built and tested (`next/script`, `next/profile`). A profile whose name ends
in `.rhai` is a script in the language [Rhai](https://rhai.rs/book). It runs once when
the profile is loaded and says which rules there are; it does not run while you type.
Scripts written for the old compiler run unchanged, with the exceptions listed
under "Different from before".

```rhai
device_start("*");
for n in 1..=4 {
    map("Num" + n, "VK_F" + n);
}
device_end();
```
```toml
[keyboard.keys]
Num1 = "F1"
Num2 = "F2"
Num3 = "F3"
Num4 = "F4"
```

Under each example here is the settings file that does the same. A test
(`next/profile/tests/documents.rs`) runs every example and compares the two.

## Names

| | Written | Example |
|---|---|---|
| a key you press | its name; `VK_` in front is allowed | `"CapsLock"` |
| a key that is sent | `VK_` and its name | `"VK_Escape"` |
| a layer: on while its key is held | `MD_00` to `MD_FE` (hexadecimal) | `"MD_00"` |
| a lock: each press switches it on or off | `LK_00` to `LK_FE` | `"LK_00"` |

Keys have the names of the settings file. The old short names work, too (`CAPS`, `ESC`,
`BSPC`, `LSFT`, `0` for `Num0`, `変換`, `한자`, ...; the list is `OTHER_NAMES` in
`next/script/src/names.rs`). Two names mean another key than in a settings file, because
the keyboards report them so: `Zenkaku` is `Grave`, `Katakana` is `KatakanaHiragana`.

## Keyboards and conditions

### device_start
### device_end

`device_start(name)`, `device_end()`: the rules in between are for keyboards with this
name. `*` stands for anything; upper and lower case are the same. A keyboard uses the
first block that fits, so put the narrower name first.

```rhai
device_start("*numpad*");
map("Numpad1", "VK_F1");
device_end();
device_start("*");
map("CapsLock", "VK_Escape");
device_end();
```
```toml
[[keyboard]]
match = "*numpad*"
[keyboard.keys]
Numpad1 = "F1"
[[keyboard]]
[keyboard.keys]
CapsLock = "Escape"
```

### when_start
### when_end

`when_start(condition)`, `when_end()`: the rules in between only apply while the condition
holds. A condition is a layer, a lock, `"IME"` (the input method is on) or a
language such as `"LANG_ja"`. Rules with a condition win over rules without one. Blocks
cannot stand inside each other; for "all of these" give a list, up to 16 long.

```rhai
map("CapsLock", "MD_00");
map("ScrollLock", "LK_00");
when_start("MD_00");
map("H", "VK_Left");
when_end();
when_start(["MD_00", "LK_00", "LANG_ja"]);
map("H", "VK_Home");
when_end();
```
```toml
[keyboard.keys]
CapsLock = { layer = "md_00" }
ScrollLock = { toggle = "lk_00" }
[[keyboard.when]]
layer = "md_00"
[keyboard.when.keys]
H = "Left"
[[keyboard.when]]
layer = ["md_00", "lk_00"]
language = "ja"
[keyboard.when.keys]
H = "Home"
```

A modifier that you hold is a condition, too: `"HELD_Shift"`, `"HELD_Ctrl"`, `"HELD_Alt"`,
`"HELD_Meta"`, left or right.

```rhai
when_start("HELD_Shift");
map("Num2", "VK_Ro");
when_end();
```
```toml
[[keyboard.when]]
held = ["Shift"]
[keyboard.when.keys]
Num2 = "Ro"
```

### when_not_start
### when_not_end

`when_not_start(condition)`, `when_not_end()`: while the condition does not hold.

```rhai
when_not_start("IME");
map("Henkan", "VK_Space");
when_not_end();
```
```toml
[[keyboard.when]]
ime = false
[keyboard.when.keys]
Henkan = "Space"
```

### when_device_start
### when_device_end

`when_device_start(name)`, `when_device_end()`: only on keyboards with this name, inside a
`device_start` block for more keyboards.

```rhai
map("A", "VK_B");
when_device_start("*numpad*");
map("Numpad0", "VK_Space");
when_device_end();
```
```toml
[keyboard.keys]
A = "B"
[[keyboard.when]]
device = "*numpad*"
[keyboard.when.keys]
Numpad0 = "Space"
```

### when_app_start
### when_app_end

`when_app_start(name)`, `when_app_end()`: only while this application is in front. A list
means one of them; a name with `!` in front, none of those. Together with a layer or a
lock, write one application as `"APP_..."` in the list of `when_start`. While nobody knows the
application in front, none of these rules applies, not even one with `!`. For a rule that works
everywhere but in one application, map the key as usual and take it back in a block for that
application (`22-changed-behaviour.md`, D).

```rhai
map("CapsLock", "MD_00");
when_app_start(["code*", "chromium", "!*private*"]);
map("F1", "VK_Escape");
when_app_end();
when_start(["MD_00", "APP_firefox*"]);
map("H", "VK_Left");
when_end();
```
```toml
[keyboard.keys]
CapsLock = { layer = "md_00" }
[[keyboard.when]]
app = ["code*", "chromium", "!*private*"]
[keyboard.when.keys]
F1 = "Escape"
[[keyboard.when]]
layer = "md_00"
app = "firefox*"
[keyboard.when.keys]
H = "Left"
```

### hands

`hands(side, keys)`: keys that you do not type with the usual hand; `side` is `"left"`,
`"right"` or `"either"`. For the whole keyboard, and used by `other_hand` of `tap_hold`.

```rhai
hands("left", ["6", "Y"]);
hands("right", ["B"]);
tap_hold("F", "VK_F", "VK_LShift", 200, #{ other_hand: true });
```
```toml
[keyboard.hands]
left = ["Num6", "Y"]
right = ["B"]
[keyboard.keys]
F = { tap = "F", hold = "LShift", typing = "other_hand" }
```

## Rules

One key, or one chord, can have one rule in a block.

### map

`map(key, to)`: `to` is a key, a layer, a lock, or a combination.

```rhai
map("CapsLock", "VK_Escape");
map("RAlt", "MD_01");
map("Pause", "LK_02");
map("F1", with_ctrl("VK_C"));
```
```toml
[keyboard.keys]
CapsLock = "Escape"
RAlt = { layer = "md_01" }
Pause = { toggle = "lk_02" }
F1 = "LCtrl+C"
```

### with_shift
### with_ctrl
### with_alt
### with_win

`with_shift(key)`, `with_ctrl(key)`, `with_alt(key)`, `with_win(key)`: the key together with
one modifier, for `map`.

```rhai
map("A", with_shift("VK_Num1"));
map("B", with_ctrl("VK_V"));
map("C", with_alt("VK_F4"));
map("D", with_win("VK_L"));
```
```toml
[keyboard.keys]
A = "LShift+Num1"
B = "LCtrl+V"
C = "LAlt+F4"
D = "LMeta+L"
```

### with_mods

`with_mods(key, shift, ctrl, alt, win)`: several modifiers, each `true` or `false`.

```rhai
map("F12", with_mods("VK_T", true, true, false, false));
```
```toml
[keyboard.keys]
F12 = "LShift+LCtrl+T"
```

### without_shift

`without_shift(key)`: the key with every Shift up that you hold. `key` can be a combination, too.

```rhai
map("Num2", without_shift("VK_Quote"));
map("Num3", without_shift(with_alt("VK_Quote")));
```
```toml
[keyboard.keys]
Num2 = "!Shift+Quote"
Num3 = "!Shift+LAlt+Quote"
```

### tap_hold

`tap_hold(key, tap, hold, milliseconds)`: one thing when tapped, another when held. `hold` is a
key or a layer. It is a hold after that time (1 to 65535), or when another key is
pressed and released meanwhile.

```rhai
tap_hold("Space", "VK_Space", "MD_00", 180);
tap_hold("CapsLock", "VK_Escape", "VK_LCtrl", 200);
```
```toml
[keyboard.keys]
Space = { tap = "Space", hold_layer = "md_00", after = 180 }
CapsLock = { tap = "Escape", hold = "LCtrl" }
```

A fifth value holds options, together or alone: `other_hand: true` (only a key of the other hand
makes it a hold), `at_once: true` (the next key that is pressed makes it a hold) and `pause:
milliseconds` (a tap at once if something was typed less than this before). They are explained in
`22-changed-behaviour.md`, A, B and E.

Without the milliseconds no time makes it a hold. The tap can be a combination.

```rhai
tap_hold("F", "VK_F", "VK_LShift", 200, #{ other_hand: true, pause: 150 });
```
```toml
[keyboard.keys]
F = { tap = "F", hold = "LShift", typing = "other_hand", pause = 150 }
```

```rhai
tap_hold("Q", "VK_Minus", "MD_08", #{ at_once: true });
tap_hold("M", with_ctrl("VK_M"), "MD_02", #{ at_once: true });
```
```toml
[keyboard.keys]
Q = { tap = "Minus", hold_layer = "md_08", after = "never", typing = "at_once" }
M = { tap = "LCtrl+M", hold_layer = "md_02", after = "never", typing = "at_once" }
```

### tap_hold_timeout_only

`tap_hold_timeout_only(key, tap, hold, milliseconds)`: only the time decides, for modifiers on
the home row. `hold` is a key; a layer needs `tap_hold`. It has the option `pause`, too.

```rhai
tap_hold_timeout_only("F", "VK_F", "VK_LShift", 250);
tap_hold_timeout_only("D", "VK_D", "VK_LCtrl", 250, #{ pause: 150 });
```
```toml
[keyboard.keys]
F = { tap = "F", hold = "LShift", after = 250, typing = "ignored" }
D = { tap = "D", hold = "LCtrl", after = 250, typing = "ignored", pause = 150 }
```

### hold_only

`hold_only(key, hold)` or `hold_only(key, hold, milliseconds)`: like `tap_hold`, but a tap does
nothing. 200 ms if you do not say.

```rhai
hold_only("CapsLock", "MD_00");
hold_only("Tab", "VK_LAlt", 300);
```
```toml
[keyboard.keys]
CapsLock = { hold_layer = "md_00" }
Tab = { hold = "LAlt", after = 300 }
```

### one_shot

`one_shot(key, modifier)` or `one_shot(key, modifier, milliseconds)`: tap it, and the modifier
applies to the next key only. With a time (up to 65535) it is forgotten after that; 0
is the same as no time. Held for 200 ms or longer it is an ordinary modifier; the option `after`
says another time.

```rhai
one_shot("LShift", "VK_LShift");
one_shot("RCtrl", "VK_RCtrl", 1000);
one_shot("RShift", "VK_RShift", 0, #{ after: 400 });
```
```toml
[keyboard.keys]
LShift = { once = "LShift" }
RCtrl = { once = "RCtrl", within = 1000 }
RShift = { once = "RShift", after = 400 }
```

### sequence

`sequence(key, keys)`: types up to 8 keys one after another.

```rhai
sequence("F9", ["VK_H", "VK_I"]);
```
```toml
[keyboard.keys]
F9 = { type = ["H", "I"] }
```

### chord

`chord(keys, to)`: 2 to 10 keys pressed together; `to` like in `map`. Details are in
`22-changed-behaviour.md`, C.

```rhai
chord(["J", "K"], "VK_Escape");
chord(["S", "D", "F"], with_ctrl("VK_C"));
```
```toml
[keyboard.keys]
"J+K" = "Escape"
"S+D+F" = "LCtrl+C"
```

### chord_within

`chord_within(milliseconds)`: how soon the last key of a chord has to follow the first, for all
chords of the keyboard. 50 ms if you do not say.

```rhai
chord_within(40);
chord(["J", "K"], "VK_Escape");
```
```toml
[[keyboard]]
chord_within = 40
[keyboard.keys]
"J+K" = "Escape"
```

### exact_modifiers

`exact_modifiers()`: every key is sent with exactly the modifiers of its rule and those you hold,
also while another key with a modifier is still down (`22-changed-behaviour.md`, G).

```rhai
exact_modifiers();
map("A", with_ctrl("VK_Left"));
```
```toml
exact_modifiers = true
[keyboard.keys]
A = "LCtrl+Left"
```

## Loops, functions, variables

This is what a script is for. Everything of the Rhai language works: `let`, `const`,
`if`, `switch`, `for`, `while`, `fn`, closures, lists, object maps, `try`. A function sees
its parameters, not the variables around it.

```rhai
fn layer(name, keys) {
    when_start(name);
    for key in keys.keys() {
        map(key, "VK_" + keys[key]);
    }
    when_end();
}
map("CapsLock", "MD_00");
map("RAlt", "MD_01");
layer("MD_00", #{ H: "Left", L: "Right" });
layer("MD_01", #{ H: "Home", L: "End" });
```
```toml
[keyboard.keys]
CapsLock = { layer = "md_00" }
RAlt = { layer = "md_01" }
[[keyboard.when]]
layer = "md_00"
[keyboard.when.keys]
H = "Left"
L = "Right"
[[keyboard.when]]
layer = "md_01"
[keyboard.when.keys]
H = "Home"
L = "End"
```

`print(...)` and `debug(...)` write into the notes that `keyrx-lab check` and the app show.

### load

`load(file)`: runs another script; its rules go into the block that is open here. It does
not share variables or functions. The file is looked for beside the script, in `stdlib`
beside it, in `~/.config/keyrx/stdlib` and in `/usr/share/keyrx/stdlib`.

```rhai
map("CapsLock", "MD_00");
when_start("MD_00");
load("arrows.rhai");
when_end();
```
```toml
[keyboard.keys]
CapsLock = { layer = "md_00" }
[[keyboard.when]]
layer = "md_00"
[keyboard.when.keys]
H = "Left"
L = "Right"
```

To share functions, use Rhai's own `import`; the file is looked for in the same places and
`.rhai` can be left out:

```rhai
import "tools" as tools;
tools::swap("CapsLock", "Escape");
```
```toml
[keyboard.keys]
CapsLock = "Escape"
Escape = "CapsLock"
```

## Mistakes

A script stops at its first mistake. The message has file and line, also inside
loops, functions and loaded files, and says what to do:

```text
main.rhai:2: there is no key "CapsLok"; did you mean "CapsLock"?
main.rhai:2: there is no function tap_hld(); did you mean tap_hold()?
main.rhai:2: this when_start is never closed; add when_end() before the device_end in line 5
```

`next/script/tests/errors.rs` holds 47 wrong scripts with their exact messages. Rules that
can never apply are left out and noted: hidden behind another rule, for a layer
no key switches on, for a language no computer reports, or in a block whose keyboards
an earlier one takes.

### A mistake of Rhai

If a block gives a value and ends with a `switch` or an `if`, Rhai can forget a `let` with a fixed value
in the same block:

```text
let key = { let hand = 1; switch hand { 1 => "VK_A", _ => "VK_B" } };
```

`hand` is then another variable or none; the old compiler chose a wrong branch or crashed. Scripts keep
the rules they had, and get a note with the line; where there is no variable at all, it is an error.
Write the `let` in front of the block. One case has no note: if the other variable has the same
name. `dropped.rs` has the details. Rhai 1.27.0
does it right (tried on 28 small scripts), the 1.23.6 used here does not. We stay with it for now: the old crates
share one version with the new ones, and such scripts would get other rules.

## Limits

| | Limit | Defined by |
|---|---:|---|
| steps, all files together; a loaded file costs 2,000 and one per byte; leaving out what has no effect counts, too | 2,500,000 | same everywhere |
| rules and blocks of conditions | 10,000 | same everywhere |
| `device_start` blocks | 500 | same everywhere |
| one file | 256 KB | same everywhere |
| lines of the script with its imported files | 65,535 | same everywhere |
| blocks `{ }` of a file, times its statements | 200 million (14,000 blocks alone) | same everywhere |
| constants of a file, counted at every use | 4 MB | same everywhere |
| files loading files / importing files | 16 / 4 deep | same everywhere |
| functions calling functions, over all loaded files | 100 deep | same everywhere |
| brackets and blocks inside each other | 100 deep | same everywhere |
| one text / list / object map | 64 KB / 10,000 / 4,000 | same everywhere |
| one name of a keyboard or application | 64 KB, like a text | same everywhere |
| names of all `device_start` / in the conditions of all rules | 100 KB / 8 MB | same everywhere |
| variables, functions | 1,000 each | same everywhere |
| memory | 32 MB more than before | last resort, this computer |
| time | 10 s | last resort, this computer |

A usual script is far from all of them: `examples/user_layout.rhai` (482 lines) loads in 5 to
8 ms, and the whole process needs 6 MB (release build, um690-01).

What bounds what:

- **Endless loops**: the steps.
- **Memory**: Rhai limits each value but not all together, and does not look into closures.
  So the memory of the process is read every 16 steps, and every 4 once the script uses more
  than 1 MB. This works on Linux and in a web page; on Windows and macOS no gauge is
  built in, a host can give one (`Host::memory`).
- **Stack**: calls and brackets have fixed limits. Values can still be nested as deep as the
  memory allows (a closure in a closure in ...), and freeing them needs stack: measured up to
  55 MB of stack at 32 MB. A script runs in its own thread with 256 MB of stack.
- **Inside one step** nothing can stop a script from within its own process. Built-in functions
  that could make something huge in one step are replaced (`bounded.rs`): `replace` and
  `to_json` stop at the size of a text, `pad` at 4 MB of copies (Rhai's limits for values do not see
  what a function keeps), `sort` never panics. The others copy a value once. That no other is missing was looked for by hand and with the scripts below;
  it is evidence and not a proof. The *time* of one step has no bound here: a search in a long text
  can take long, and is only noticed afterwards.
- **Leaving out what has no effect** (`CapsLock;`, `if nosuch {}`) is done by Rhai before the script
  runs, as it always was. Nothing can stop that either, and 256 KB of `{}` took 90 s
  (not optimized). So `compile.rs` counts blocks, statements and constants first, and refuses
  the file if it is too much.
- **The true bound is another process.** `keyrx_profile::apart::load(path)` starts the program
  again as a child (`read-profile FILE`), which reads the script and prints the rules. The child gets
  1 GB of address space (on Linux and macOS) and 20 s, then it is killed. `keyrx-lab` and
  the host load scripts only like this; a test (`next/lab/tests/architecture.rs`) fails if a
  program under `next/` runs one itself. Two exceptions: `keyrx-migrate`, which runs once for a
  file you name and needs the old compiler, too; and the web page. On Windows only the time is
  enforced; a job object belongs into `os-windows`.
- **In a web page** there is no other process, no clock for the 10 s, no thread, and about 1 MB of stack.
  What holds there: the steps, all limits for sizes, the bounded functions, and
  the memory gauge. The gauge looks only every 4 to 16 steps, and one step can copy all a script
  has, so the page can need several times the 32 MB for a moment. What does not: a script made to fill the stack ends the
  instance of the module ("Maximum call stack size exceeded" or "memory access out of bounds"),
  and the page must load it again. The app should let the host run scripts.

A main profile that is a link must lead to a file of the same form (`.rhai` to `.rhai`).

A script cannot see the time, chance, the network, or any file except scripts that it
loads. `eval`, `sleep` and `timestamp` give an error. Paths with `..` or from `/` are refused; a
link may lead out of the folder only to another `.rhai` file, so that people can keep
their profiles elsewhere. The same script always gives the same keymap.

### Hostile scripts, measured

`cargo test --release -p keyrx-profile --test hostile -- --nocapture`: each in a process of its own
under `ulimit -v` of 1 GB, on um690-01 while it was very busy; on a quieter run most took a third to
a half of the time (endless loop: 1,063 ms). Peak MB is `VmHWM`, of which the test program itself needs about 5.
Address space was at most 457 MB, 256 of it for the stack. 74 scripts, no crash. Six more came later (constants in blocks, `if`
and `switch`; `pad` and lists with functions that keep a list): no crash, at most 35 MB, 182 ms.

| Script | ms | Peak MB | Stopped by |
|---|---:|---:|---|
| endless loop | 3,360 | 6 | steps |
| endless loop in try | 3,837 | 5 | steps |
| list in itself | 10,441 | 7 | time |
| map in itself | 11,628 | 9 | time |
| map grows | 3,418 | 18 | steps |
| many full variables | 99 | 35 | memory |
| calls with calls | 10,032 | 35 | time |
| closures keep lists | 109 | 35 | memory |
| curry doubles | 147 | 42 | memory |
| curry of lists doubles | 107 | 37 | memory |
| chain of closures | 2,544 | 64 | memory |
| curry shares, printed | 458 | 36 | memory |
| deep chain of lists | 7,350 | 81 | steps |
| deep chain of maps | 1,761 | 48 | memory |
| closure keeps itself | 3,334 | 6 | steps |
| sorts long lists | 10,024 | 6 | time |
| searches long texts | 10,055 | 6 | time |
| splits long texts | 10,034 | 5 | time |
| sort that contradicts itself | 1,788 | 6 | nothing: it is allowed |
| blocks side by side | 975 | 30 | blocks and statements |
| blocks in blocks | 679 | 22 | blocks and statements |
| empty maps | 3,222 | 27 | nothing: it is allowed |
| most blocks | 5,163 | 13 | an ordinary error |
| many cases | 1,290 | 18 | nothing: it is allowed |
| large files without end | 6,193 | 34 | steps |
| largest file of names | 110 | 26 | blocks and statements |
| many variables in a file | 4,598 | 24 | an ordinary error |
| prints without end | 2,818 | 6 | steps |
| loads without end | 1,006 | 6 | steps |

The other 45 ended in under 1 s with at most 20 MB: text doubles; list doubles; list in list doubles; list of long texts; chain of closures, compared; closures share closures, printed; deep calls; deep calls in deep brackets; the same through four imports; deep calls by closures; sorts long texts; replace multiplies; replace multiplies in try; replace of nothing and of a letter; closures share closures, as texts; closures share closures, compared; a huge blob; pads lists with lists; constants double; constant texts add up; blocks of nothing; empty statements; many rules; many rules for one key; many blocks; many conditions; many functions; deep brackets; deep blocks; large file; throws a chain; loads itself; imports itself; loads in a ring; loads by calls; loads a huge file; path out of the folder; absolute path; import out of the folder; link to a secret; a folder; a device; reads the time; sleeps; evaluates.

## In a web page

`keyrx-web` runs scripts with the cargo feature `scripts`, which is off by default because of its
size: `wasm-pack build --release --target nodejs next/web` makes 704,881 bytes without it and
2,804,588 with it (247,572 and 819,960 with `gzip -9`). What bounds a script there is said above.

## Same as before

`next/migrate/tests/scripts` compares with the old compiler and `convert`: same rules in the
same order, same layers, and the same scripts accepted.

Measured with `KEYRX_EVENTS=1000000 KEYRX_SCRIPTS=60000 cargo test --release -p keyrx-migrate
--test scripts -- --nocapture`:

| What | Compared | Differences |
|---|---|---:|
| Random scripts with all functions, loops, functions, loaded files, statements without effect, constant expressions, `try` | 60,000 (42,167 accepted by both, the rest by neither; 566,184 rules; 62,628 loaded files) | 0 |
| Scripts of this repository | 29 (26 accepted by both, 3 by neither) | 0 |
| Typing: old engine and compiler against the new ones, 9 examples | 8,283,180 key events | 0 |

The 3 are two parts of a stdlib that only work inside a block, and `keyrx_compiler/examples/advanced.rhai`.

24 deliberate mistakes in the new code: the tests caught 22 at first. One of the two others showed
a missing test (calls over loaded files), the other a check that was there twice. Now 24 of 24. A review from outside then found faults that no test looked
for: wrong files in *why*, memory in one step, statements without effect. After the repair 16 more
deliberate mistakes in that code: 16 of 16 caught; after a second review 6 more, 6 caught.

### Different from before, on purpose

| | Before | Now | Why |
|---|---|---|---|
| `eval`, `sleep`, `timestamp` | worked | error | no clock, no hidden code |
| `import` | looked in the folder the program was started in | beside the script | it depended on who started it |
| `try` around a block that is not closed, or a block in a block | went on, rules got lost silently | ends the script | nobody could say where a rule belongs |
| `try` around a limit in a loaded file | went on | ends the script | the limits are for all files together |
| more than 16 conditions, 10,000 rules, 500 `device_start`, 256 KB, values over the limits above | allowed | error | memory |
| more than 1,000 variables at once; very many blocks or files (see Limits) | allowed | error | time and memory |
| text of an error that `catch` gets | Rhai's | the messages of this document, for our functions and limits | they say what to do |
| `e.source` of a caught error inside a function of an `import`ed file | the path | not there | it named files as the computer does, and `"" + e` changed with it |
| line of an error that `catch` gets (`e.line`), inside a function of an `import`ed file | line in that file | a higher number | the lines of all files are numbered through, so that a message always names the right file |
| how often and in which order `sort` calls its function | Rust's sort | another | one that contradicts itself must not panic |
| 2 to 2.5 million steps in one file | error | allowed | the steps are now for all files together |
| `print` | to the terminal | into the notes | a host has no terminal |
| a missing `device_end` before the next `device_start` | silent | allowed with a note | probably a slip |

## Not possible

- A program never changes a script. `write_editable_copy` writes a new settings file with the
  same rules instead, never over an existing file. `keyrx-migrate convert FILE --out NEW` does not
  replace a file either.
- A script does not run while typing: no rule can depend on what was typed before,
  except through layers.
- Names for layers: `MD_00` is called `md_00` in explanations.

## Proposed, not built

- `layer("nav")` gives a free `MD_xx` whose name is `nav`, which makes *why* readable.

New functions use the words of the settings file (`other_hand`, `pause`, `after`,
`chord_within`, `hands`). A chord has no time of its own, because the engine has one per keyboard.
What a settings file cannot say is refused, because the rules travel as one from the
process that runs the script (`apart.rs`).

Where: one function in `next/script/src/extras.rs`, one line in `usage.rs` (messages) and a section
here; the test of this document fails for a function without a section.

## For the next person

- `next/script/src`: `run.rs` files and limits, `compile.rs` what is done before a script runs, `lines.rs` which
  file a line belongs to, `bounded.rs` built-in functions with a limit, `printing.rs` `print`, `api.rs` the functions, `extras.rs` those for new features, `conditions.rs` the `when_...` blocks, `state.rs` open blocks and
  rules so far, `finish.rs` the keymap in the order of the old compiler, `errors.rs` and
  `usage.rs` the messages, `names.rs` keys and layers.
- `next/profile/src`: `lib.rs` both forms, `files.rs` disk, clock and memory, `copy.rs` the editable
  copy, `apart.rs` the other process.
- A new `Action` that names a layer needs a line in `finish.rs` (`Layers::action`) and in
  `copy.rs` (`same_rule`).
- When `next/migrate` goes, its test goes too; `next/script/tests` stays.
