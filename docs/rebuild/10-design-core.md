# Core: one state machine, time as an input

Status: built and running (`next/engine`, 1,325 lines, no dependencies).

## The problem today

| Fact | Where |
|---|---|
| State lives in several places (device state, tap-hold processor, event queue, held outputs), 3,932 product lines | `keyrx_core/src/runtime` |
| The host decides the result: how often it calls `tick` changes when a waiting key is decided | `Remapper::tick` |
| Keyboards are visited in the order of a hash map, so two keyboards due at once are handled in a random order | `Known::KeyboardsInHashOrder` |
| Three more defects follow from split state (settings stick to a key; a layer stays on; a latched modifier is forgotten) | `next/migrate/tests/known_defects.rs` shows each on the old engine alone |

## Options

**A. Repair the current core.** Keeps every consumer. Rejected: the four
defects come from where the state is, so each repair is a change of structure
in 3,932 lines, with the old behaviour as the only specification.

**B. One pure state machine with time as input (recommended).**
`engine.key(at, device, key, press)` and `engine.advance(now)` are the only two
ways in; `next_deadline()` tells the host when to wake up. Out come the keys to
send and, for an observer, every decision with its reason.

**C. Event sourcing with a general rule engine** (every state derived from the
log at each event). Most analysable. Rejected: cost grows with the log, and B
already gives the same log because the engine is deterministic: the input alone
reproduces everything.

**D. Use another project's engine (kanata, keyd).** Rejected: it would end the
AGPL project's own identity, adopt a configuration language much larger than
ours, and neither gives reasons for its decisions (see `02-alternatives.md`).
No code of theirs was read for this design.

## What the design guarantees, and what checks it

| Guarantee | Check |
|---|---|
| Same input, same output | no clock, hash map or `std` in the crate: `next/lab/tests/architecture.rs` |
| A late timer changes nothing | property test: any extra `advance` calls give the same output |
| No key stays down after all are released | property test (configurations with an endless one-shot are left out: that one may wait for its key) |
| Same behaviour as today | differential test against the old engine, below |
| One decision, one reason | both places in `taphold.rs` that settle a tap-hold key report `Decided { outcome, why, after, limit }`; the property test "every key gets a finished explanation" fails if one is missing |

**Differential test.** Two runs with different seeds, 10,000 made-up
configurations each: 48,177,798 key events, 36,935,744 keys sent, 6,485,960
tap-or-hold decisions, **0 differences**. 95,638 of 200,000 streams ended before their
last event because the old engine reached one of its four known defects; from
there on the two are *meant* to differ, so nothing after that point is compared.

**Speed.** One key event, one thread of um690-01 with other work running, the
owner's profile; reading the clock costs 20 ns of every figure:

```
old engine                229 ns  ████████████████████████
new engine                 52 ns  █████
new engine, reasons kept   58 ns  ██████
```

"Old engine" is `Remapper`, the entry the daemon uses: it includes the timer
tick, finding the keyboard and its text name on every event. The function inside
it, `process_event`, takes 51 ns in the project's own benchmark, so the gain comes
from the shape around it, not from faster rules. Nobody will feel either: it
is headroom for keeping reasons, not a selling point.

This is the core only. The delay a person feels is dominated by the OS path,
which was not measured (`?`).

## Decisions inside the engine

- **Specific before general.** Rules with conditions are tried before rules
  without; within each, file order. This is what the old one did, now written
  down in one place (`Block::new`).
- **Keys typed during an undecided tap-hold wait** and are handled afterwards
  with the time they were really pressed.
- **A release undoes what its press did**, whatever the layers are by then.
  This is the rule whose absence made layers stay on in the old engine.
- **`typing = "decides" | "ignored"`** says whether another key makes a hold.
  Not yet built, and expected by users of other tools: "decides on press",
  opposite-hand, prior-idle, chords. Each is one more `Typing` variant or
  `Action`, and one more branch in `taphold.rs`.
