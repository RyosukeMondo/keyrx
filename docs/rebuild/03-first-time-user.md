# A first-time user, before and after

A fresh Claude that knew nothing of keyrx got a browser and five jobs, no
manual. It counts clicks, key presses and page changes. Its minutes are not a
person's. Full notes, 48 screenshots: `~/.local/share/keyrx-rebuild/ux/before/`
on um690-01.

## Before (daemon 1.1.0, pretend keyboard)

| Job | Actions | Done |
|---|---:|---|
| 1. Is it working? | 5 | yes, with doubt |
| 2. CapsLock becomes Esc | 10 | yes |
| 3. Space: tap = space, hold + H = left | about 20 | yes |
| 4. Why was that a tap (or a hold)? | about 16 | **partly** |
| 5. Put everything back | 12 | yes |

Where it got lost, worst first:

1. **The Test tab shows no events.** "WASM Ready", but typing and clicking left
   "0 events" (`img/before-simulator-empty.png`). Cause not investigated.
2. **The program cannot say why.** Tap and hold rows both read "tap_hold
   (triggered)"; the answer took subtracting two timestamps by hand.
3. **"Layer" is never offered.** A hold wants "modifier 0-255" out of 257 buttons
   `MD_00`... (`img/before-hold-modifier.png`).
4. **Contradictions.** "1 keyboard grabbed" above "No devices connected".
5. **Three saves for one key**; history restores only one version back.

Best part, kept in the new design: the "Review changes" dialog in plain words.

## After: the two mockups, walked by Claudes that had not seen them

Same jobs, same counting. Two differences to keep in mind: the mockups do not
drive a real keyboard, so there is no saving to a daemon; and job 4 asked for
*two* wrong keys to be explained, with exact timings, which is harder than before.

```
actions, first time      before   A    B
2 one key                  10     3    4   ███ -> █
3 tap, hold, layer         20     8   10   ██████ -> ██
4 why                      16     4    2   █████ -> █
5 back to the start        12     3    7   ████ -> █ / ██
                          ----  ---  ---
jobs 2 to 5                58    18   23
```

| | before | A, keyboard | B, sentences |
|---|---|---|---|
| Could say why a key came out | partly | yes | yes |
| Walks | 1 | 2 | 3 |
| Blocking findings: first walk, last walk | - | 1 bug, 2 false statements | 1 loss of data, 2 |
| Blocking findings left | - | 0 known: each has a test | 0 known: each has a test |

The last fixes were checked by tests and by looking at the screens, not by one
more fresh walk. Notes and screenshots: `ux/after-a`, `after-a2`, `after-b`,
`after-b2`, `after-b3` beside the "before" folder.

What the walks changed: the explanation page now shows the session it was opened
from; the reason names the key that was let go too early; the limit can be
changed where the reason is read; saving first says what stays readable; an offer
names its price.

## A or B?

**Recommendation: A as the main screen, with B's sentences in it.** Both are
equally fast for one key. A also shows what is still free and which key a layer
gives, which a list cannot. B is better to *read*: "tap Space for space, hold it
longer than 200 ms for ..." belongs in A's side panel and in the list of
changes, and pressing a key to find its rule works in both.

Not tested with people, with a real JIS keyboard, with an input method on, or
with a screen reader. A person is likely to need more time than these counts
suggest, before and after alike.

## Known weak points

- The explanation page says "layer nav" and "Left" where the mockups say "while
  Space is held" and an arrow. Explanations must leave the engine as parts, not as
  text (stage 3).
- Mistakes in a configuration file are reported in English only.
- A limit found on the explanation page has to be set again on the main page.
