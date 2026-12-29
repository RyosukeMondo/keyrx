# Core: one state machine, time as an input

Status: built and running (`next/engine`, about 2,600 lines, no dependencies).

## The problem today

| Fact | Where |
|---|---|
| State lives in several places (device state, tap-hold processor, event queue, held outputs), 3,932 product lines | `keyrx_core/src/runtime` |
| The host decides the result: how often it calls `tick` changes when a waiting key is decided | `Remapper::tick` |
| Keyboards are visited in the order of a hash map, so two keyboards due at once are handled in a random order | `Known::KeyboardsInHashOrder` |
| Seven more defects follow from split state (settings stick to a key; a layer stays on; a latched modifier is forgotten; one of two keys switches off a layer for both; a key that waited is judged by the wrong time; two about one-shot modifiers) | `next/migrate/tests/known_defects.rs` shows each on the old engine alone |

## Options

**A. Repair the current core.** Keeps every consumer. Rejected: the eight
defects come from where the state is, so each repair is a change of structure
in 3,932 lines, with the old behaviour as the only specification.

**B. One pure state machine with time as input (recommended).**
`engine.key(at, device, key, press)` and `engine.advance(now)` are the ways in
(and `set_ime`, `set_app` and `detach`, which take the time as well); `next_deadline()` tells the host when to wake up. Out come the keys to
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
| Time never goes back, and no time makes it loop | property tests with late and huge times |
| No key stays down after all are released, or after the keyboard is unplugged | property tests (configurations with an endless one-shot are left out: that one may wait for its key) |
| A release ends only what its press began | property test with repeats and releases of keys that were never pressed |
| Same behaviour as today | differential test against the old engine, below |
| One decision, one reason | both places in `taphold.rs` that settle a tap-hold key report `Decided { outcome, why, after, limit }`; the property test "every key gets a finished explanation" fails if one is missing |

**Differential test.** Two runs with different seeds (101 and 202), 40,000 made-up
configurations each: 294,017,160 key events, 228,963,516 keys sent, 39,933,037
tap-or-hold decisions, **0 differences**. All 800,000 streams were
compared from their first event to their last (97.6% before stage 2). Before each key it runs a copy of the new
engine ahead and types something else if the old engine would reach one of its
eight known defects or one of the rules that were changed on purpose
(`22-changed-behaviour.md`), because from then on the two are *meant* to differ. Where
chance finds no such key, the run lets go of what is down or waits: 309,396 steps,
0.1% of the events. So the changed rules themselves are *not* covered by this comparison; the property
tests and models of `next/engine/tests` cover them. Not compared: auto-repeat (the old Linux daemon drops it before the
engine) and releases of ruled keys that were never pressed; for these
`next/config/tests/typing.rs` says what is right.

Does the comparison notice a mistake? In stage 0, 30 mistakes were put into the new code one
at a time (defects of the old engine put back, a wrong order, a lost key, a
recording without its start, ...). The tests missed five at first;
after new tests for those they caught all 30. The mistakes put into the rules of
stage 2 are counted in `22-changed-behaviour.md`.

**Speed.** One key event, one thread of um690-01 with other work running, the
owner's profile; reading the clock costs 20 ns of every figure:

```
old engine                217 ns  ████████████████████████
new engine                 49 ns  █████
new engine, reasons kept   56 ns  ██████
```

"Old engine" is `Remapper`, the entry the daemon uses: it includes the timer
tick, finding the keyboard and its text name on every event. The function inside
it, `process_event`, takes 51 ns in the project's own benchmark, so the gain comes
from the shape around it, not from faster rules. Nobody will feel either: it
is headroom for keeping reasons, not a selling point. After stage 2 the machine was
busier; in five runs of both in turn the median was 60 to 101 ns before stage 2 and 70 ns after it
(the clock's 20 included), so it did not get slower.

This is the core only. The delay a person feels is dominated by the OS path,
which was not measured (`?`).

## Decisions inside the engine

- **Specific before general.** Rules with conditions are tried before rules
  without, a rule for "nav and game" before one for "nav"; otherwise file order,
  in one place (`Block::new`). The old engine did the same except for "off"
  conditions: a rule for "neither A nor B" after one for "not A" was never tried.
  `convert` leaves such rules out, so nothing changes for the user.
- **Keys typed during an undecided tap-hold wait** and are handled afterwards
  with the time they were really pressed.
- **A key means what it meant when it was pressed.** Everything that changes modifiers
  or layers takes its turn behind an undecided key: presses, the release of a
  modifier or layer key, and the end of a one-shot modifier. `next/engine/tests/meaning.rs`
  checks it against a model that knows only the order of the events.
- **One queue for all keyboards**, since modifiers and layers are for the whole
  computer. Which rules a key has is a matter of its keyboard.
- **A tap always types.** An output that is held is sent again by `tap` and `type` (up,
  then down); two keys that *hold* one output are one.
- **A release undoes what its press did**, whatever the layers are by then.
  This is the rule whose absence made layers stay on in the old engine.
- **`typing = "decides" | "at_once" | "ignored" | "other_hand"`** says whether another key makes a
  hold, and `pause` that nothing does in the middle of a word.
- **A chord is one more kind of undecided key** (`chord.rs`): its first key waits in the same queue, so
  chords, tap-hold keys and one-shot modifiers need no rules about each other.
- **The host tells, the engine never asks:** input method and application in front
  are inputs with a time, so a recording holds them and gives the same result again.
- **The one decision that is taken back** is the roll over two layer keys (`Decision::Rolled`): the first was held
  since the second went down, nothing has been sent since, so it can still become the tap it was.
- **What the user holds and what a rule adds are two things** (`exact_modifiers`, `held`, `!Shift+`): the engine knows for every modifier
  that is down whether a finger holds it.

## Not solved yet

What was here until stage 2 is solved; `22-changed-behaviour.md` says how, and
who notices. Left, each known and accepted for now:

- **The engine does not see the mouse.** A one-shot Shift tapped shortly and used for a click still
  applies to the next key. Only the host could tell it.
- **The input method and the application count when a key is handled, not when it was pressed.** A
  key that waited while they changed follows the new ones: that is where it arrives.
- **Two keys that hold one output are one**, so rolling from one to the other types one letter.
- **The modifier of a combination** such as `LCtrl+C` counts for a plain key pressed while the
  combination is down, as in the old engine (`22-changed-behaviour.md`, section 1).

One difference is meant and not reported: the old engine let the parts of a
keyboard pattern overlap, so that `ab*b` matched "ab". The new one does not.
