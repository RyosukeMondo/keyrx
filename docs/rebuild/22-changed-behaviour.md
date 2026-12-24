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
- A combination such as `LCtrl+C` counts as a modifier key, since undoing it changes Ctrl.
  Unplugging the keyboard ends such a release at once.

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
