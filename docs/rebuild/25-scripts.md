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
lock, write one application as `"APP_..."` in the list of `when_start`. It needs a host that
tells the application; until then no application is known.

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
makes it a hold) and `pause: milliseconds` (a tap at once if something was typed less than this
before). They are explained in `22-changed-behaviour.md`, A and B.

```rhai
tap_hold("F", "VK_F", "VK_LShift", 200, #{ other_hand: true, pause: 150 });
```
```toml
[keyboard.keys]
F = { tap = "F", hold = "LShift", typing = "other_hand", pause = 150 }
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

## Limits

| | Limit | Defined by |
|---|---:|---|
| steps, all files together; a loaded file costs 2,000 and one per byte | 2,500,000 | same everywhere |
| rules and blocks of conditions | 10,000 | same everywhere |
| `device_start` blocks | 500 | same everywhere |
| one file | 256 KB | same everywhere |
| files loading files / importing files | 16 / 4 deep | same everywhere |
| functions calling functions, over all loaded files | 100 deep | same everywhere |
| brackets and blocks inside each other | 100 deep | same everywhere |
| one text / list / object map | 64 KB / 10,000 / 4,000 | same everywhere |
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
- **Inside one step** nothing can stop a script from within its own process.
  The limits above are tested against the hostile scripts below, which is evidence and not a
  proof. **The true bound is another process**: a program that must not
  die, such as the one that holds the keyboard, uses `keyrx_profile::apart`: it starts
  itself as a child that prints `apart::answer(path)`, and reads that with
  `apart::load_apart(command, path)`. The child gets 1 GB of address space (on Linux and
  macOS) and 20 s, then it is killed. **The host should do this for scripts.** On Windows
  only the time is enforced; a job object belongs into `os-windows`.
- **In a web page** there are no threads and about 1 MB of stack. A hostile script (not a
  usual one: all examples run) can make the page's engine stop with "memory access out of
  bounds"; the page must then create it again. The app should let the host run scripts.

A script cannot see the time, chance, the network, or any file except scripts that it
loads. `eval`, `sleep` and `timestamp` give an error. Paths with `..` or from `/` are refused; a
link may lead out of the folder only to another `.rhai` file, so that people can keep
their profiles elsewhere. The same script always gives the same keymap.

### Hostile scripts, measured

`cargo test --release -p keyrx-profile --test hostile -- --nocapture`: each in a process of its own
under `ulimit -v` of 1 GB, on um690-01 with much other work running. Peak MB is `VmHWM`, of which
the test program itself needs about 5 (release) to 10 (not optimized). Address space was at most 463 MB,
256 of it for the stack. 56 scripts, no crash.

| Script | ms | Peak MB, release | tests | not optimized | Stopped by |
|---|---:|---:|---:|---:|---|
| endless loop | 1,365 | 5 | 6 | 9 | steps |
| endless loop in try | 1,397 | 5 | 6 | 9 | steps |
| list in itself | 5,201 | 7 | 7 | 15 | size of a list |
| map in itself | 1,901 | 10 | 10 | 19 | size of a map |
| map grows | 3,348 | 19 | 20 | 23 | steps |
| many full variables | 60 | 35 | 36 | 38 | memory |
| calls with calls | 10,020 | 34 | 35 | 38 | time |
| closures keep lists | 115 | 35 | 35 | 38 | memory |
| curry doubles | 125 | 41 | 42 | 46 | memory |
| curry of lists doubles | 119 | 37 | 38 | 42 | memory |
| chain of closures | 1,453 | 65 | 65 | 97 | memory |
| chain of closures, compared | 222 | 14 | 15 | 24 | an ordinary error |
| curry shares, printed | 86 | 36 | 37 | 40 | memory |
| deep chain of lists | 4,229 | 80 | 82 | 95 | steps |
| deep chain of maps | 749 | 48 | 49 | 87 | memory |
| closure keeps itself | 2,038 | 5 | 6 | 9 | steps |
| deep calls in deep brackets | 6 | 8 | 8 | 23 | depth |
| the same through four imports | 25 | 14 | 14 | 38 | depth |
| sorts long lists | 10,011 | 5 | 6 | 10 | time |
| searches long texts | 10,003 | 5 | 6 | 10 | time |
| splits long texts | 10,004 | 5 | 6 | 10 | time |
| largest file of names | 313 | 25 | 26 | 29 | nothing: it is allowed |
| many variables in a file | 73 | 16 | 17 | 20 | an ordinary error |
| prints without end | 2,640 | 5 | 6 | 10 | steps |

The other 32 ended in under 1 s with at most 16 MB in all three builds: text doubles, list doubles, list in list doubles, list of long texts, closures share closures, printed, deep calls, deep calls by closures, sorts long texts, many rules, many rules for one key, many blocks, many conditions, many functions, deep brackets, deep blocks, large file, throws a chain, loads itself, imports itself, loads in a ring, loads by calls, loads without end, loads a huge file, path out of the folder, absolute path, import out of the folder, link to a secret, a folder, a device, reads the time, sleeps, evaluates.

## In a web page

`keyrx-web` runs scripts with the cargo feature `scripts`, which is off by default because of its
size: `wasm-pack build --release --target nodejs next/web` makes 453,027 bytes without it and
2,423,386 with it (171,046 and 697,031 with `gzip -9`). A page has no process apart: a script made
to fill the stack ends the instance of the module, and the page must load it again.

## Same as before

`next/migrate/tests/scripts` compares with the old compiler and `convert`: same rules in the
same order, same layers, and the same scripts accepted.

Measured with `KEYRX_EVENTS=1000000 KEYRX_SCRIPTS=60000 cargo test --release -p keyrx-migrate
--test scripts -- --nocapture`:

| What | Compared | Differences |
|---|---|---:|
| Random scripts with all functions, loops, functions, loaded files | 60,000 (54,988 accepted by both, the rest by neither; 848,709 rules; 111,939 loaded files) | 0 |
| Scripts of this repository | 29 (26 accepted by both, 3 by neither) | 0 |
| Typing: old engine and compiler against the new ones, 9 examples | 8,244,300 key events | 0 |

The 3 are two parts of a stdlib that only work inside a block, and `keyrx_compiler/examples/advanced.rhai`.

24 deliberate mistakes in the new code: the tests caught 22 at first. One of the two others showed
a missing test (calls over loaded files), the other a check that was there twice. Now 24 of 24.

### Different from before, on purpose

| | Before | Now | Why |
|---|---|---|---|
| `eval`, `sleep`, `timestamp` | worked | error | no clock, no hidden code |
| `import` | looked in the folder the program was started in | beside the script | it depended on who started it |
| `try` around a block that is not closed, or a block in a block | went on, rules got lost silently | ends the script | nobody could say where a rule belongs |
| `try` around a limit in a loaded file | went on | ends the script | the limits are for all files together |
| more than 16 conditions, 10,000 rules, 500 `device_start`, 256 KB, values over the limits above | allowed | error | memory |
| 2 to 2.5 million steps in one file | error | allowed | the steps are now for all files together |
| `print` | to the terminal | into the notes | a host has no terminal |
| a missing `device_end` before the next `device_start` | silent | allowed with a note | probably a slip |

## Not possible

- A program never changes a script. `write_editable_copy` writes a new settings file with the
  same rules instead, never over an existing file.
- A script does not run while typing: no rule can depend on what was typed before,
  except through layers.
- Names for layers: `MD_00` is called `md_00` in explanations.

## Proposed, not built

- `on_press` as an option of `tap_hold` (the next *press* makes it a hold): the engine cannot do it.
- `layer("nav")` gives a free `MD_xx` whose name is `nav`, which makes *why* readable.

New functions use the words of the settings file (`other_hand`, `pause`, `after`,
`chord_within`, `hands`). A chord has no time of its own, because the engine has one per keyboard.
What a settings file cannot say is refused, because the rules travel as one from the
process that runs the script (`apart.rs`).

Where: one function in `next/script/src/extras.rs`, one line in `usage.rs` (messages) and a section
here; the test of this document fails for a function without a section.

## For the next person

- `next/script/src`: `run.rs` files and limits, `api.rs` the functions, `extras.rs` those for new features, `conditions.rs` the `when_...` blocks, `state.rs` open blocks and
  rules so far, `finish.rs` the keymap in the order of the old compiler, `errors.rs` and
  `usage.rs` the messages, `names.rs` keys and layers.
- `next/profile/src`: `lib.rs` both forms, `files.rs` disk, clock and memory, `copy.rs` the editable
  copy, `apart.rs` the other process.
- A new `Action` that names a layer needs a line in `finish.rs` (`Layers::action`) and in
  `copy.rs` (`same_rule`).
- When `next/migrate` goes, its test goes too; `next/script/tests` stays.
