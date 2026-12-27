# Steps to completion

## State, 28 December 2026

| Part | State |
|---|---|
| Engine, TOML, recordings | merged; two outside reviews, 0 blocking left; explanations checked against the facts in 1,000,000 random cases |
| Scripts (Rhai) | merged; two outside reviews, 0 blocking left. Move to Rhai 1.27 when the old crates go |
| Linux service | merged; four outside reviews; the last one says fit for daily use (with pretend keyboards; systemd on a real machine, real keyboards and suspend are not checked); the way out survives a worker that dies or hangs, no key twice at the give-back (5 of 200 under load, now 0 of 800). Rules for one program work on X11, sway and KDE (tried without a screen), not on GNOME with Wayland. Only pretend keyboards so far. A key tapped while a keyboard is taken or given back and the PC stalls (up to 20 ms, forced) no longer stays down: 73 -> 6 until the next press, 4 -> 0 at the end, for 9 lost of 4,022 taps; without stalls all zero; reviewed twice, 0 blocking. Traced again: 12 of 12 lost taps are a limit of the kernel, and nothing stays wrong after one; at the speed of a hand 0 of 464 with the same stalls (`21-linux-host.md`) |
| App | merged, with the repairs of the fifth walk (rules and comments are no longer lost: 58,247 random cases, 0 lost). The sixth fresh walk and four outside reviews of the repairs after it are in `26-app.md`. Not tried as a real Tauri window with the service |
| Release line | two packages for Linux, `keyrx-service` and `keyrx-app` (deb, tar), built twice with the same bytes, installed, removed and started by systemd in containers; Windows: only the lab tool; never tried on a real desktop; CI runs on GitHub for every push: all crates on Linux, Windows and macOS, the window with walks in a browser, and both packages |
| Windows, telling keyboards apart | measured on the owner's PC: without a driver the keyboard is never known in time (0 of 52), so rules for one keyboard need a driver: `kbdaddid`, read by keyrx |
| Windows driver | our own only for the test Windows, not to grow: 0.1.3.0 loads there with Driver Verifier and Memory Integrity on; 20,000 of 20,000 events carried the right keyboard number; keyrx rules for one keyboard worked. Faults tried in the VM: 40 times unplugged with a key held, service killed, start without test signing, hibernation: all keyboards stay usable (`27-windows-driver.md`). Sleep cannot be tried in this VM |
| Windows host | merged: works without a driver on real Windows 11 in the test VM (`29-windows-host.md`), looked at from outside after each repair, 0 blocking left. Shift with the number pad, keys at a pause and a slow hook of another program are repaired; Raw Input tells which keys went past the hook (allowed by the owner on 27 December). A package for a trial on a real PC is ready (`next/os-windows/tools/trial/`); never on a real PC yet. Rules for single keyboards tried with pretend drivers and the test driver only |
| macOS | merged (`31-macos-host.md`): the same host without a driver, tested with pretend keyboards, on GitHub, too; no real key has gone through it yet. A trial for the owner is made by `next/os-macos/tools/trial/pack.sh` |

Before a release: the old workflows `release.yml` and `build-installer.yml`
publish on tags `v*.*.*` and must be switched off.

```
0 slice (done) -> 1 Linux host -> 3 app ----> 4 daily use -> 7 remove old, release
                  2 engine extras ---^          |
                  5 Windows (from 1's trait) ---+--> 7
                  6 macOS   (from 1's trait) ---+--> 7
```

| Stage | Passes when |
|---|---|
| **0. Slice** | done: 86 tests, 292 M events without a difference, three pages on the real engine |
| **1. Linux host** | on a pretend keyboard: all 6 safety layers of `13-design-os.md` tested one by one, including kill -9 and a frozen process; owner's profile sends the same as the old daemon end to end; added delay p99 under 1 ms; no open network port; the recorder is off after every start, forgets on stop, screen lock and pause key, and a test shows that nothing is written or sent without the save command; profiles, devices and status through the CLI with `--json` |
| **2. Engine extras** | done, see `22-changed-behaviour.md` (rules per app wait for a host that tells the application); passed when: opposite-hand and prior-idle hold, chords, rules per app, and the points under "Not solved yet" in `10-design-core.md`: each with a property test and an explanation sentence; the comparison with the old engine still shows 0 differences |
| **3. App** | chosen mockup in Tauri 2; a fresh person or Claude does the five jobs without help and can say *why* for a wrong key; the save dialog names the letters that stay readable and asks; explanations arrive as parts, not text, so all screens use the same words; window visible in under 500 ms; keyboard only and a screen reader reach everything |
| **4. Daily use on linux-5090** | the owner chooses the day; the old daemon stays installed and one command goes back; 14 days without returning to it |
| **5. Windows** | tested on the Dell with files built elsewhere: hook survives a forced timeout, sleep, UAC and sign-out; JIS keys; list of games and windows that do not work is measured, not guessed |
| **6. macOS** | the same list on a Mac |
| **7. Remove and release** | old crates, `.krx`, old screens gone (Rhai lives on in `keyrx-script`); documents checked for dead paths by a test; CI on; release by the owner |

Sizes, to judge effort (new source lines, estimated from the parts that are
kept or replaced, not measured): host and Linux 6-7,000 of which about 5,600 move
over; app 5-8,000; Windows 3-4,000 of which most is reviewed old code; macOS
1,500-2,500 new.

## Can be done at the same time

| Package | Touches only | Needs |
|---|---|---|
| A. host + Linux + safety | `next/host`, `next/os-linux` | - |
| B. engine extras | `next/engine`, `next/config`, `next/journal/src/words.rs` | - |
| C. app screens | `next/app` | - (decided: A with sentences of B) |
| D. Windows | `next/os-windows` | A's trait (first day of A) |
| E. macOS | `next/os-macos` | A's trait, a Mac |
| F. release line: cargo-xwin, installer, licence list, CI file | `.github`, `scripts` | - |

A, B, C and F share no folder. C works against
the WASM engine until A's socket exists, and stage 3 passes only with A.

Added after the decisions in `17-decisions.md`:

| Package | Touches only | Passes when |
|---|---|---|
| G. scripts | `next/script`, `next/profile` | every script the old compiler accepts gives the same keymap; errors and *why* name file and line; hostile scripts end within the limits |
| H. Windows keyboards | `next/os-windows*`, `docs/rebuild/24-windows-keyboards.md` | the ways compared with sources and numbers, one recommended; a test plan and finished program for the Dell |

## Decisions of the owner

See `17-decisions.md`. Open: the three questions at the end of `28-yamy.md`.
