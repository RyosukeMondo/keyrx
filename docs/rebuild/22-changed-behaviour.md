# What the new engine does differently on purpose

Each entry: before, now, example, who notices, whether the file has to say so.
"Before" is the old engine and the new one until stage 2. The names in
brackets are the ones `keyrx-migrate fuzz` counts (`next/migrate/src/changed.rs`):
the comparison allows a stream to differ only from the decision at which the
rule acts. Old *defects* are another list (`next/migrate/src/known.rs`).

## 1. A modifier counts for a key pressed while it was down (`ReleaseWaits`)

- **Before:** while a tap-hold key was undecided, the release of Shift or of a layer
  key took effect at once, so a key typed by rolling off Shift came out small.
- **Now:** while a key is undecided, the release of an earlier key waits its turn if undoing it
  changes modifiers or layers. Other earlier keys are released at once as before.
- **Example:** F is F or Ctrl. Shift down, F down, Shift up, F up: before `f`, now `F`.
- **Who notices:** fast typists with home-row or space tap-hold keys. A
  program sees Shift go up later than the finger, by at most the limit of the
  undecided key. If that key becomes a hold, both are down for a moment in the
  order they were pressed (Shift, Ctrl, then Shift up).
- **In the file:** nothing.
- Only actions made purely of modifiers (`LShift`, `LCtrl+LAlt`) and layers wait. A combination
  that types a key (`F1 = "LCtrl+C"`) is released at once as before: its modifier belongs to its own
  key, and waiting made Ctrl+F of an F rolled after it.
- Unplugging the keyboard ends such a release at once.
- **A possible later improvement, not built:** the modifiers of a combination could end with the next
  key press. Today a key pressed while `F1 = "LCtrl+C"` is down gets the Ctrl, if it is
  a plain key or is decided before F1 goes up. The old engine does the same.

## 2. A one-shot modifier counts for a key pressed in time (`OneShotOutlasts`)

- **Before:** if the time of a one-shot modifier (`within`) ran out while the next key was undecided,
  that key came out without it, although it was pressed in time.
- **Now:** the modifier stays for every key that was pressed before its end, and ends in its
  turn: before the first key pressed later.
- **Example:** one-shot Shift with `within = 900`; F is F or Ctrl. Shift tapped, F pressed
  890 ms later and released after 100 ms: before `f`, now `F`.
- **Who notices:** users of `once` with `within` and tap-hold keys. The modifier can be
  down longer than `within`, by at most the limit of the undecided key.
- **In the file:** nothing.

## 3. A one-shot modifier is for the next key on any keyboard (`OneShotOfAllKeyboards`)

- **Before:** Shift tapped on one keyboard was held for the computer, so a key typed on
  another keyboard got it, but only a key of the first keyboard ended it.
- **Now:** the next key typed on any keyboard gets it and ends it. A one-shot key that is held
  while another keyboard types is an ordinary modifier, too.
- **Example:** one-shot Shift on the left keyboard, then X on the right one, then Y:
  before `XY`, now `Xy`.
- **Who notices:** people with two keyboards, or a keyboard and a separate number pad.
- **In the file:** nothing.

## 4. A key waits for an undecided key of any keyboard (`WaitsForOtherKeyboard`)

- **Before:** only keys of the same keyboard waited for an undecided key and could decide it.
- **Now:** keys of every keyboard wait and decide, since layers and modifiers are for the whole
  computer. Which rules a key has is still a matter of its own keyboard. Undecided
  keys of two keyboards are decided in the order they were pressed.
- **Example:** Space (hold: layer nav) down on one keyboard, H typed on the other within the
  limit: before `h`, now Left.
- **Who notices:** people with split or two keyboards, for the better; somebody typing on
  a second keyboard while a tap-hold key of the first is down sees up to the limit of
  delay there. Unplugging the keyboard of the undecided key lets the others go on at once.
- **In the file:** nothing.

## 5. A one-shot key held or pressed again is an ordinary modifier

- **Before:** a one-shot key pressed while its modifier was waiting only cancelled it, even if it
  was then held; and one held for long without typing (Shift and a mouse click) still
  applied to the next key.
- **Now, pressed again (`OneShotPressedAgain`):** the key holds the modifier until it is released,
  and leaves nothing behind. So a tap cancels, and a hold is an ordinary Shift. The
  cancelled modifier goes up when the finger does, not when it goes down.
- **Now, held (`OneShotHeld`):** a one-shot key that is down for `after` milliseconds (200 unless the
  file says otherwise, the same word and number as for tap-hold keys) leaves nothing behind. `within`
  could not serve for this: it says how long the modifier waits *after* the key, and 0 means for ever.
  "Used with another key is an ordinary modifier" was true before and still is.
- **Example:** one-shot Shift. Tap, then hold it and type AB: before `ab`, now `AB`.
  Hold Shift for a second, click, release, type A: before `A`, now `a`.
- **Who notices:** everybody with a one-shot key, mostly as something that no longer goes
  wrong. **Somebody who taps slowly**, longer than 200 ms, no longer gets the modifier
  on the next key and has to raise the number.
- **In the file:** nothing, or `RShift = { once = "RShift", after = 400 }`.

## 6. A tap always types its key (`TapSentAgain`)

- **Before:** the key of a `tap` or `type` action was not sent if another key held the same
  output at that moment. Typing E and rolling onto a macro `T E` lost the last letter.
- **Now:** that output goes up and down again, and stays down for the key that holds it.
- **Who notices:** fast typists with macros or two keys for one letter. A program that watches
  a held key sees it go up and down once.
- **In the file:** nothing.
- **Kept:** two keys that *hold* one output (`Q = "E"` while E is down) are still one, and the second
  sends nothing. There is no better rule for everybody: a typist would like a second letter, but
  in a game the first key would flicker, and the release could belong to either. A
  modifier is never sent again: it is down, which is all it is for.

# New, and off unless the file asks for it

## A. Only the other hand makes a hold: `typing = "other_hand"`

`A = { tap = "A", hold = "LShift", typing = "other_hand" }`

| Next key while A is undecided | Result |
|---|---|
| of the other hand, pressed and released | hold, as with `"decides"` |
| of the same hand, and it only types something | A is a **tap at once**, so slow rolls stay letters |
| of the same hand, after a key of the other hand that is still down | waits: the **first** key pressed says which hand it is. A down, J down, S down, J up gives Shift+J, Shift+S; A let go before J is a rolled word and types `ajs` |
| of the same hand, but a modifier, layer, one-shot or tap-hold key | waits: both may be held together; typed on its own it makes A a tap |
| thumb key (Space, Alt, Meta, Muhenkan, Henkan, Katakana/Hiragana), media or unknown key | goes with both hands: decides like the other hand |
| none before the limit | hold: Shift and a mouse click still work |

- **Known consequence** of "the first key pressed decides the hand" (kept on purpose). A is A or Shift, J is
  J or Ctrl. A, J and S pressed, then S, J and A released: J is of the other hand, so A is Shift, and S is
  of the other hand than J, so J is Ctrl: Shift+Ctrl+S. A, Space and D pressed, Space released before A:
  Space goes with both hands, so A is Shift: Shift+Space. If A is released first, both are letters.
- After a tap at once the key is an ordinary key: the letter is down until the finger goes up.
- Hands go by the *place* of the key, the way a touch typist types on US, ISO and JIS keyboards
  (6 right, B left); `next/engine/src/hands.rs` has the list. The file can say otherwise per keyboard:
  `[keyboard.hands]` with `left`, `right` and `either`.
- A masked recording then tells the hand of a hidden key (`#L0`), and only then: without it
  the decision could not be replayed. That is about one bit per key more.
- The idea is known from QMK ("chordal hold") and ZMK ("positional hold-tap"), from their public documentation.

## B. No hold in the middle of a word: `pause = 150`

`F = { tap = "F", hold = "LCtrl", pause = 150 }`: pressed less than 150 ms after another key
that typed something was *pressed*, F is a tap at once, without any delay.

- What counts is a key that typed something (not a modifier or layer key), on any keyboard, F itself included.
  Between presses, not releases, and by when they were pressed, not when a wait ended.
- As with A, the key is then an ordinary one until its release.
- Without `tap`, the key does nothing in the middle of typing (`check` notes it).
- Cost: Ctrl+C right after a word needs the pause.
- A recording never begins within such a pause, because its first key could not be explained.
- Known from ZMK's documentation as "require-prior-idle".

## C. Chords: `"J+K" = "Escape"`

Two to ten keys left of the `=`. All of them have to go down within `chord_within` milliseconds of the
first (50 unless `[[keyboard]]` says otherwise), in any order, on one keyboard. A chord can send
keys, type, hold a layer or switch one; not tap-or-hold, not one-shot.

| Case | Rule |
|---|---|
| Only one chord fits | it happens as soon as its last key is down |
| A longer one still fits (`J+K` and `J+K+L`) | waits for it until the time is over, a key is released or another key is pressed; then the longest complete chord counts |
| Two of one length share a key | the one that was complete first |
| No chord | the first key is an ordinary key, pressed when it was pressed; the next one can begin a chord of its own |
| A member is a tap-hold key | chord first; if none, its limit counts from its real press |
| Release | the first key that is released ends what the chord does; the others do nothing more |
| Conditions (`when`) | as they are for the first key; a more specific rule wins (`"JA"` and `"ja"` are the same condition for that, as for an app or a device) |
| Keys typed meanwhile | wait behind it like behind a tap-hold key, at most 32 |

- Cost: a key that is part of a chord comes up to `chord_within` later when typed alone and held;
  a short tap or a next key ends the wait at once. Keys without a chord have no delay.
- Fast typists who roll over two neighbours of a chord will trigger it: choose keys
  that do not follow each other in words, or a shorter time. Nothing here looks at a pause before a chord (`?`
  whether anybody needs it).
- The keys of a chord stay readable in a masked recording, and `telling_keys` names them.

## D. Rules for one application: `app = "firefox*"`

```toml
[[keyboard.when]]
app = ["code*", "chromium", "!*private*"]   # one of the first two, and not the last
[keyboard.when.keys]
H = "Left"
```

- Patterns like those for keyboards (`*`, case ignored), compared with every name the host gives for the
  application in front: `Engine::set_app(at, names, ...)`. On Linux `keyrx apps` tells the class of
  the program, never a title (`21-linux-host.md`); on Windows keyrx looks itself (`29-windows-host.md`).
- **While it is not known, no rule that asks for it applies**, neither `app = "x"` nor `app = "!x"`:
  a rule may not act where it is not known to be allowed. That is so before the first word, when the
  source ends or hangs, and wherever the system does not tell (GNOME on Wayland). `keyrx status` says
  then how many rules are off, where they are and why, and `keyrx why` says "application not known". No window in front
  is something that is known: there `!x` applies.
- So both wishes can be written:

```toml
# Only where it is surely not the game:
[[keyboard.when]]
app = "!game"
[keyboard.when.keys]
CapsLock = "LCtrl"
```
```toml
# Everywhere but in the game, also while nobody knows the program:
[keyboard.keys]
CapsLock = "LCtrl"
[[keyboard.when]]
app = "game"
[keyboard.when.keys]
CapsLock = "CapsLock"
```

- Changing the application sends nothing by itself. A key that is down keeps doing what its press
  began, and its release undoes that. Everything due before the change happens before it.
- A key that still waits (behind an undecided key or for a chord) gets the rules of the application
  that is in front when it is handled, because that is where its output arrives. The input method
  works in the same way.
- Which application is in front is private. A masked recording has the *patterns* that matched
  instead of the names, and leaves out changes that no rule asks about; so it tells that a rule for
  `bank*` was in use, and never a name or title the configuration does not contain. A recording that shows all keys shows the names, too.
- The format of a recording has the number 3 since then (`null` for names: not known). An older file is refused with
  "made by an older version ... record it again".

## E. The next key makes it a hold at once: `typing = "at_once"`, `after = "never"`

`B = { tap = "Enter", hold_layer = "nav", after = "never", typing = "at_once" }`: the way of yamy and other
older tools. Both options stand alone, too.

| Case | Result |
|---|---|
| B down, H down | hold at the *press* of H; H is typed at once, with the layer |
| B held alone for ten seconds, released | tap: with `never` only another key makes it a hold |
| B down, C down, B up, and C is such a layer key, too | B was only rolled over: it is **tapped**, C goes on as the held one |
| the same, but something was typed in between | B was a hold and stays one |
| `never` with `typing = "ignored"` | nothing can make it a hold: always a tap. The reader allows it, the app does not offer it |

- **Who wants it:** people with many layers under the letters of one hand. No key is ever late: what `"decides"` keeps
  waiting until a release is typed at its press.
- **Cost:** a letter rolled into another makes a hold. So it is for keys whose tap is seldom in the middle of a word, or for fingers that are used to it.
- In a roll the tap comes when the finger leaves B, not before. Only layers are rolled: a modifier has already gone out.

## F. What the user holds: `held = ["Shift", "!Ctrl"]`, and `"!Shift+Quote"`

```toml
[[keyboard.when]]
held = ["Shift", "!Ctrl", "!Alt", "!Meta"]
[keyboard.when.keys]
S = "!Shift+Quote"   # with Shift alone, S types : and not *
```

- `Shift`, `Ctrl`, `Alt` and `Meta` mean either side. What counts is what the *user* holds, also through a rule such as `N` = Shift. The Ctrl of
  `A = "LCtrl+Left"` is not held by the user.
- `!Shift+Ro` lets every Shift go for this key and puts it back after it.
- Letting go of Alt or Win alone opens a menu in some programs, so there is only `!Shift`.

## G. Only the modifiers that were asked for: `exact_modifiers = true`

Without it a key pressed while `A = "LCtrl+Left"` is down gets the Ctrl of that rule (section 1). With it every key goes out with
the modifiers of its own rule and those the user holds.

- The modifiers of a combination stay down until another key wants them up or no key is down: `LAlt+Tab` pressed again and again
  goes on switching windows.
- For one keyboard, in `[[keyboard]]`.

# How it was checked, and what is left (25 December 2026)

Everything above is built, in settings files and in scripts (`25-scripts.md`).

| What | Command | Result |
|---|---|---|
| Old engine against new | `keyrx-migrate fuzz --configs 40000 --seed 101`, and `202` | 294,017,160 key events, **0 differences**; 800,000 of 800,000 streams compared to their end (before: 97.6%) |
| New engine before stage 2 against now, on configurations without new features | a throw-away program, not in the repository | 390,314,674 events: 5 differences in 8,000,000 streams. The 3 that were looked at are one thing: two one-shot modifiers of two keyboards that end in the same microsecond go up in the order they were pressed, before in the order the keyboards were attached |
| Scripts for the old compiler | `KEYRX_EVENTS=300000 KEYRX_SCRIPTS=30000 cargo test --release -p keyrx-migrate --test scripts` | 30,000 random scripts, 2,486,970 key events, 0 differences |
| Speed, owner's profile | `keyrx-migrate speed`, the engine before and after in turn, 5 times | median 60 to 101 ns before, 70 ns after, on a busy machine: not slower |
| The three pages | `next/ui-lab/*/walk.test.mjs` | pass. The walk of page b holds a key for 230 ms of real time and failed twice while the machine was overloaded |

After an outside review (25 December 2026) the same was run again, since the review changed rule 1, table A
and the reader of settings files:

| Finding | Now | Test |
|---|---|---|
| A typo in `{ ... }` ended the program (and the page) | the grammar is checked first; a problem with its line | `next/config/tests/broken.rs`: files cut anywhere, tokens removed, doubled, swapped |
| `F1 = "LCtrl+C"` rolled into a tap-hold key made a shortcut of it | rule 1 is for pure modifiers and layers | `a_combination_that_types_does_not_color_the_next_key` |
| A, J, S with the other hand first was `ajs` | the first key says which hand | `the_first_key_that_follows_says_which_hand_it_is` |
| 70,000 layers took over 100 s | refused with a line in 0.6 s; limits in `next/config/src/limits.rs` | `broken.rs` |
| A press that a chord used up could stay in the queue unnoticed by tests | the code was right; the mistake only shows as a false "repeats" in the explanation | `only_a_repeated_key_is_said_to_repeat` |
| A release that waited could end a **later** press of its key: LShift up and down again while a chord with it was forming, and the chord ended as soon as it began (found by the test above with another seed) | events are numbered; a release ends the latest press before it | `a_release_never_ends_a_later_press` |
| Another configuration while typing was only read | 4,000 random changes with undecided, layer, one-shot and chord keys down: nothing stuck or doubled, then like a fresh start | `next/host/tests/changes.rs` |

Old against new: 294,100,992 events (seeds 101 and 202), **0 differences**, 800,000 of 800,000 streams to their
end. 30,000 random scripts: 0 differences. Nine deliberate mistakes in what the review touched: all caught.
After the last repair (events have an order) the comparison and the scripts were run again with the same
result, and every property test of engine, journal, config and host ran 200,000 cases without a failure.
**Many cases alone prove little:** 200,000 did not find that fault either. The made-up typing now uses few
keys and short gaps (`next/engine/tests/common`), finds it after 1,432 cases, and passes 200,000 with the repair.
The walks of pages a and explain pass; that of page b holds keys in real time and is **not settled**: at a
load of 26 to 41 it passed 2 of 6 times, and with the engine before the review 1 of 6. Speed was not measured again.

After a second outside review (25 December 2026) nothing in what the engine sends had to change; four things it
*said* were wrong:

| Finding | Now | Test |
|---|---|---|
| S was "released too soon" though it was still down: a key of its own hand had made it a tap | says which key did; the same for a tap because of `pause` | `next/journal/tests/reasons.rs` |
| L "does not belong to a chord" though it does; K of another keyboard, too | "no chord here has it together with J", or names the other keyboard | the same |
| J, then K after the time for J+K: the chord was not mentioned | both keys name it, how late K was and the limit; in the answer itself up to 300 ms after the limit | the same |
| "Still counts: it was down when this key was pressed" was false or said twice | each release counts once, and a key of a chord names the chord | the same, and `truth` |
| An unclosed `"""` was reported at the end of the file | reported where it opens | `next/config/tests/broken.rs` |

`next/journal/tests/truth` compares every sentence of every explanation, English and Japanese, with the bare
list of key events, the rules and what was sent; keys that were down before the start are in it. It found more:
"too late" for a key whose first partner was already up, "not complete in time" for a chord whose key had gone
to another chord or whose condition had gone, the end of a one-shot key told on the card of another one with the same
modifier, and no release for keys that waited when their keyboard was unplugged. All are repaired.
1,000,000 cases (`KEYRX_CASES=1000000 cargo test -p keyrx-journal --test truth`) without a false sentence. Two sentences
("too many keys were waiting") need 32 keys down and never came up there. Seven deliberate mistakes: all caught. The engine
got more notes, so the old engine was compared again: 294,100,992 events, 0 differences; 30,000 scripts, 0 differences.

- **What the comparison does not cover.** A stream is led around the changed rules (309,396 steps,
  0.1% of the events), so the rules themselves, and all of A to D, rest on the
  models and property tests in `next/engine/tests` and on the examples in `next/config/tests`.
- **Deliberate mistakes.** 46 were put in, at least two for every rule and feature: 43 were caught at
  first. Two of the others showed missing tests (two thumb keys are not one hand; a key of another keyboard ends
  the wait for a chord), which exist now and fail with the mistake. The third changed nothing that can be seen, and the
  code became simpler. The three for rule 2 were caught because the engine never came to an end.
- **The owner's profiles.** 5 of 6 files convert with 0 differences. The sixth calls a function the old
  compiler does not know either. They only map single keys: no tap-hold, one-shot, layer, macro
  or condition. So **none of the rules 1 to 6 can act there**.

Left:

- No host tells the application or its window yet, so rules per application only work in tests, recordings and the lab.
- The mouse is not seen; the input method and the application count when a key is handled
  (`10-design-core.md`, "Not solved yet").
- The 200 ms after which a one-shot key is an ordinary modifier, and the 50 ms for chords, are choices, not
  measurements: nobody has typed with them on a real keyboard.
- The pages of `next/ui-lab` have no controls for the new settings.
