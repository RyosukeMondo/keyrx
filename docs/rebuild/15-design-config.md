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
| `tap`, `hold` or `hold_layer`, `after = 200` | key | tap or hold, and the limit in ms |
| `typing = "decides"`, `"ignored"`, `"other_hand"` | tap-hold key | which other key makes it a hold |
| `pause = 150` | tap-hold key | a tap if something was typed less than this before |
| `once`, `within = 0`, `after = 200` | key | one-shot modifier, how long it waits, from when on it is an ordinary one |
| `type = ["H", "I"]`, `layer`, `toggle` | key | as they say |
| `"J+K" = ...` | left of `=` | a chord |
| `chord_within = 50` | `[[keyboard]]` | time for the keys of a chord |
| `left`, `right`, `either` | `[keyboard.hands]` | keys not typed with the usual hand |
| `layer`, `device`, `ime`, `language`, `app` | `[[keyboard.when]]` | conditions; all must hold |

The rules behind them are in `22-changed-behaviour.md`.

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
