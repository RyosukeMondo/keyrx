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
