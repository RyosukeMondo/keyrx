# Configuration language

## Today

A Rhai program (`.rhai`) is run by the compiler into a binary (`.krx`), and the
screen generates Rhai text. There are two parsers with shared builders, and the
real meaning of a file is only known after running it.

## Options

**A. Keep Rhai and `.krx`.** Nothing to move. Rejected: a program cannot be
edited by a screen without losing what the author wrote; errors come from the
language, not from the keyboard; `.krx` needs frozen enum numbers.

**B. Declarative TOML only.** One file, one parser, read directly by the daemon; no
build step, no binary format. This was recommended first.

**C. Two forms with one result (decided by the owner, `17-decisions.md`).** A TOML
settings file for everybody, a Rhai script for experts, for the freedom of loops and
functions. Both give the same `Keymap` directly; no form is translated into the other
to be used, and no binary format is in between:

```
 profile.toml --> keyrx-config --\
                                  >-- keyrx-profile --> Keymap --> engine
 profile.rhai --> keyrx-script --/     (by file ending)
```

What A was rejected for is answered so: a screen never edits a script but can write an
editable copy; errors and *why* name file and line of the script; `.krx` is gone. The rest of
this document is about the settings file; scripts are in `25-scripts.md`.

```toml
version = 1

[[keyboard]]
match = "*"

[keyboard.keys]
CapsLock = "Escape"
Space = { tap = "Space", hold_layer = "nav", after = 180 }

[[keyboard.when]]
layer = "nav"
[keyboard.when.keys]
H = "Left"
```

All problems of a file are reported together (except an error in the TOML
itself, which is reported alone), each with its line and a guess at
what was meant: `line 7: there is no key "Escpae"; did you mean "Escape"?`

The text goes through a check of the grammar first (`next/config/src/syntax.rs`). Only a text without a
mistake reaches `toml_edit`: that library goes on building around a mistake, and version 0.23.10 panicked
there on a missing comma. `next/config/tests/broken.rs` cuts, removes, doubles and swaps.

At most 10,000 rules and conditions, 1,000 layers, 500 `[[keyboard]]` and 100 names in one condition
(`next/config/src/limits.rs`; scripts share the first and third). Reading, writing and
reading again a file at the limit took up to 1.6 s on a busy machine.

A rule that can never apply is a problem, too: a second rule for the same key
and conditions, a `[[keyboard]]` behind one that takes the same keyboards, a
condition without keys, a layer no key switches on. What is odd but harmless (a
layer that no rule is for, "layer off" for a layer that is never on) is a note of
`keyrx-lab check`.

## Everything a file can say

| Setting | Where | Means |
|---|---|---|
| `tap`, `hold` or `hold_layer`, `after = 200` | key | tap or hold, and the limit in ms; `after = "never"`: no time makes it a hold. `tap` can be a combination, `"LCtrl+Z"` |
| `typing = "decides"`, `"at_once"`, `"ignored"`, `"other_hand"` | tap-hold key | which other key makes it a hold |
| `pause = 150` | tap-hold key | a tap if something was typed less than this before |
| `once`, `within = 0`, `after = 200` | key | one-shot modifier, how long it waits, from when on it is an ordinary one |
| `type = ["H", "I"]`, `layer`, `toggle` | key | as they say |
| `"!Shift+Ro"` | key, right of `=` | Ro without the Shift that the user may hold |
| `"J+K" = ...` | left of `=` | a chord |
| `chord_within = 50` | `[[keyboard]]` | time for the keys of a chord |
| `exact_modifiers = true` | `[[keyboard]]` | every key goes out with the modifiers of its rule and those the user holds, no others |
| `left`, `right`, `either` | `[keyboard.hands]` | keys not typed with the usual hand |
| `layer`, `device`, `ime`, `language`, `app`, `held = ["Shift", "!Ctrl"]` | `[[keyboard.when]]` | conditions; all must hold |

The rules behind them are in `22-changed-behaviour.md`.

## Changing a file in place

A screen changes a file that somebody may also write by hand. So it keeps *changes*, never a
whole new file (`next/config/src/change`, `next/config/src/edit`; as JSON in `next/web/src/edit.rs`):

```
 file as opened --read--> base --+
                                 +-- changes(base, draft) --> list
 what the window shows --> draft-+                             |
 file as it is now --read-----------> rebase(list, now) <------+
                                        |-- applies ----> edit(text now, applies) --> new text
                                        |-- conflicts --> ask the user        + comments that went
                                        `-- already there
```

A change says where (keyboard; for a rule its keys and conditions), what `was` there and what is there
`now`. It is only made where `was` is still true, so nothing is overwritten unseen. `inverse` takes it
back. Layers come and go with the rules that name them.

**What counts as the same.** Two configurations are the same if every key does the same. The order of
rules for *different* keys, layers nobody uses, and the letter case of names in conditions are no
differences. `before` names the rule for the same keys that is tried next, or the keyboard that
is, if the place is not the usual one.

**What `edit` touches.** Only the entries concerned. Of a value only the options that differ change, in the
quotes the file uses. A new rule goes behind the others with the same conditions, or else into a new
`[[keyboard.when]]` at the end of its keyboard. Line ends, the byte order mark, spaces and
order of the rest stay. The text library is only used to find the places; it never writes the file.
Afterwards the new text is read and compared with what was asked for; if it is not that,
nothing is changed and there is an error.

**Comments.** A comment belongs to what is in the same line or directly below it, without an empty line
between, and goes with it. Every comment that goes is in `removed`, with its line and its rule.

- A comment with an empty line below it stands for itself and stays, unless the whole keyboard goes.
- If the last rule under some conditions goes, the conditions go, with their comments. So does an empty
  section for a layer that no key switches on any more: the file could not be read with it.
- If a value becomes another kind (`{ tap = ... }` to `"A"`), comments inside its braces go.
- A rule that must be tried earlier or later is taken out and written anew, and its comments
  are in `removed`. Seldom that also happens to the other rules for the same key under conditions,
  when they would change places without it.

**Errors.** `not_read`, `unfit` (the file says something else than the changes began with: rebase),
`would_not_read` (for example the last key for a layer goes and its rules stay), `cannot_say`,
`not_in_place`. The file is never written anew instead.

**Rebase.** For tap-hold and one-shot keys each option is compared by itself: one side changes `after`,
the other `tap`, and both are kept. The same option changed to two values is a conflict, with the names of
the options, what is there now, and the change that makes this side win (`mine`, to be added behind
`applies`). Two limits: if both sides changed the *order* of rules for one key, this side's order is
made and that is not called a conflict; and the order between two *different* chords is not told apart.

**Tests** (`next/config/tests/edit`). Random files with all three forms of tables, comments
everywhere, CRLF, byte order marks, escapes and values over several lines; what a file says is compared by code of
the test, not by `changes`. `KEYRX_CASES=300000 cargo test -p keyrx-config --test
edit`: 300,000 random cases for each of 5 properties, 0 failures. The random files showed these mistakes,
all repaired: hands written before the keys of a dotted table; two rules that changed places when a
third one went; an order that could not be taken back. An example showed one more: an empty line above a comment did not
separate. Of 17 mistakes put in on purpose 12 were noticed at first. Three more are noticed since there are
tests for orders and for `mine` in JSON; one was in a line that did nothing, which is gone; the last one
switches off the comparison after an edit, which no test can notice while `edit` makes no mistake.

One change in a file with 9,001 rules, 900 of them for each key, took 0.9 to 1.4 s (test build, not
measured in a browser); reading it once took 0.04 s. The rest is the comparing of all conditions of a key with
each other, which grows with the square of their number.

`toml_edit` (MIT or Apache-2.0) was in use before; no library is new. The web module grew
(`wasm-pack build --release --target nodejs next/web`):

| Bytes | Before | With `edit`, `changes`, `rebase` |
|---|---:|---:|
| without scripts (`gzip -9`) | 821,303 (289,159) | 1,162,434 (418,898) |
| with scripts (`gzip -9`) | 2,913,979 (850,047) | 3,238,656 (978,351) |

## Lost, on purpose

In a settings file: loops and functions (a script has them), and modifier numbers `MD_00` to
`MD_FE` (they become named layers `md_00`, which can be renamed afterwards).

## Does the owner's configuration behave the same?

Moving is a choice now: a script can stay a script. For who moves, `keyrx-migrate convert PROFILE` translates, writes TOML, **reads that TOML
back**, and types about 670,000 to 970,000 made-up key events into the old engine with
the old profile and the new engine with the new one. It writes a file only if
every key sent is the same, and
names the rules that no key of the comparison got to.

| Profile | Result |
|---|---|
| owner's `capslock-escape` (`.rhai` and `.krx`) | 0 differences |
| owner's `hm` (empty) and `config.krx` | 0 differences |
| 8 shipped examples | 0 differences; one rule of example 05 was reached only in a longer run of 3,820,188 events |
| `examples/user_layout` | 0 differences; 384 of 2,504 streams stop early at a known defect of the old engine |

Source: a read-only copy of the backup. The running daemon was not touched. The
owner's `example.rhai` is not a valid profile for the old compiler either.

Moving by hand has one trap: the old parser reads `Katakana` as the combined
Katakana/Hiragana key, the new one as the separate Katakana key that some
keyboards have. `convert` handles it; a person must write `KatakanaHiragana`.

The owner's profiles contain no tap-hold key, so for tap-hold the evidence is the
examples and the made-up configurations, not the owner's own file.
