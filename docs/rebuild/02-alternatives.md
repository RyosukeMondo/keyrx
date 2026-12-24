# Alternatives survey for the keyrx rebuild (as of 2026-12-24)

Web-only research from official docs, repos and release APIs. "n/c" = not confirmed
(not found in the pages read; this is not proof of absence). Statements about keyrx come
from the task brief and were **not** checked against its source. Pages were read through a
summarising fetch tool: re-open the link before quoting a detail.

## 1. Versions, licence, platform, mechanism

| Tool | Latest (date) | Licence | OS / mechanism | Privileges |
|---|---|---|---|---|
| kanata | [1.13.0 (2026-12-18)](https://api.github.com/repos/jtroo/kanata/releases/latest) | [LGPL-3.0](https://github.com/jtroo/kanata) | Linux `/dev`; Windows LL hook or Interception; macOS Karabiner virtual HID driver ([README](https://github.com/jtroo/kanata)) | sudo on Linux (avoidable) and macOS ([README](https://github.com/jtroo/kanata)); Input Monitoring ([issues](https://raw.githubusercontent.com/jtroo/kanata/main/docs/platform-known-issues.adoc)) |
| keyd | [2.6.0 (2025-12-19)](https://api.github.com/repos/rvaiya/keyd/releases/latest) | [MIT](https://github.com/rvaiya/keyd) | Linux only, evdev+uinput ([README](https://github.com/rvaiya/keyd)) | root service; `keyd` group for app mapper |
| Karabiner-Elements | [17.0.0 (2026-11-26)](https://github.com/pqrs-org/Karabiner-Elements/releases) | [Unlicense](https://github.com/pqrs-org/Karabiner-Elements) | macOS 13–27, DriverKit virtual HID ([repo](https://github.com/pqrs-org/Karabiner-Elements)) | background services, Accessibility/Input Monitoring, driver extension ([install](https://karabiner-elements.pqrs.org/docs/getting-started/installation/)) |
| AutoHotkey v2 | [2.0.35 (2026-12-19)](https://api.github.com/repos/AutoHotkey/AutoHotkey/releases/latest) | [GPL-2.0](https://raw.githubusercontent.com/AutoHotkey/AutoHotkey/v2.0/license.txt) | Windows, keyboard hook / hotkeys ([docs](https://www.autohotkey.com/docs/v2/Hotkeys.htm)) | user; UI access or admin for elevated windows ([FAQ](https://www.autohotkey.com/docs/v2/FAQ.htm)) |
| PowerToys KBM | [0.103.3551 (2026-12-22)](https://github.com/microsoft/PowerToys/releases) | [MIT](https://github.com/microsoft/PowerToys) | Windows, keyboard hook ([Learn](https://learn.microsoft.com/en-us/windows/powertoys/keyboard-manager)) | user; admin for elevated windows |
| QMK | [0.35.0 (2026-11-29)](https://docs.qmk.fm/ChangeLog/20261129) | [GPL-2.0](https://github.com/qmk/qmk_firmware) | in the keyboard; OS-independent | none on host (flashing aside) |
| VIA | releases repo [3.0.0 (2023-03)](https://api.github.com/repos/the-via/releases/releases/latest); web app cadence n/c | [GPL-3.0](https://github.com/the-via/app) | GUI for QMK boards over USB | n/c |
| ZMK | [0.3.0 (2025-08-01)](https://api.github.com/repos/zmkfirmware/zmk/releases/latest) | [MIT](https://github.com/zmkfirmware/zmk) | in the keyboard (Zephyr, BLE/USB) | none on host |
| ZMK Studio | [0.3.1 (2025-01-20)](https://api.github.com/repos/zmkfirmware/zmk-studio/releases/latest) | [Apache-2.0](https://github.com/zmkfirmware/zmk-studio) | Chrome/Edge or native app ([docs](https://zmk.dev/docs/features/studio)) | serial group on Linux |
| keymapper | [5.8.3 (2026-12-24)](https://api.github.com/repos/houmain/keymapper/releases/latest) | [GPL-3.0](https://github.com/houmain/keymapper) | Linux, Windows, macOS (Karabiner driver), FreeBSD | privileged `keymapperd` + user client |
| xremap | [0.15.21 (2026-12-13)](https://api.github.com/repos/xremap/xremap/releases/latest) | [MIT](https://github.com/xremap/xremap) | Linux | sudo or documented non-root setup |
| input-remapper | [2.2.1 (2026-06-12)](https://api.github.com/repos/sezanzeb/input-remapper/releases/latest) | [GPL-3.0](https://github.com/sezanzeb/input-remapper) | Linux, evdev | system service |
| KMonad | [0.4.5 (2026-05-03)](https://api.github.com/repos/kmonad/kmonad/releases/latest); [maintainer warns of pauses](https://github.com/kmonad/kmonad) | [MIT](https://github.com/kmonad/kmonad) | Linux uinput; Windows LL hook; macOS IOKit+kext per [tutorial](https://raw.githubusercontent.com/kmonad/kmonad/master/keymap/tutorial.kbd) (current driver n/c) | n/c |

## 2. Features

| Tool | Tap-hold depth | Chords / macros / layers | Per-app | Per-device |
|---|---|---|---|---|
| kanata | many variants: press, release, key lists, opposite-hand, per-key `require-prior-idle` ([guide](https://raw.githubusercontent.com/jtroo/kanata/main/docs/config.adoc)) | chords v2, sequences, chorded text expansion, macros, tap-dance, layers | only via TCP + external tool ([guide](https://raw.githubusercontent.com/jtroo/kanata/main/docs/config.adoc)) | include/exclude lists; per-device logic is macOS-only ([guide](https://raw.githubusercontent.com/jtroo/kanata/main/docs/config.adoc)) |
| keyd | `overload`, `overloadt/t2/i`, `lettermod`, tap timeout ([man](https://raw.githubusercontent.com/rvaiya/keyd/master/docs/keyd.scdoc)); opposite-hand n/c | chords, macros, composite layers, oneshot, toggle, swap | [experimental](https://github.com/rvaiya/keyd) (X, sway, GNOME) | `[ids]` sections |
| Karabiner | [to_if_alone](https://karabiner-elements.pqrs.org/docs/json/complex-modifications-manipulator-definition/to-if-alone/), [to_if_held_down](https://karabiner-elements.pqrs.org/docs/json/complex-modifications-manipulator-definition/to-if-held-down/), delayed action; opposite-hand primitive n/c | [simultaneous](https://karabiner-elements.pqrs.org/docs/json/complex-modifications-manipulator-definition/from/simultaneous/) chords (50 ms), variables as layers | [yes](https://karabiner-elements.pqrs.org/docs/json/complex-modifications-manipulator-definition/conditions/) | yes (same page) |
| AutoHotkey | hand-scripted; [two-key combos, fire-on-release](https://www.autohotkey.com/docs/v2/Hotkeys.htm) | full scripting language | `#HotIf` | not native; [AutoHotInterception](https://github.com/evilC/AutoHotInterception) |
| PowerToys KBM | none documented | shortcut chords, text, launch app/URL; no layers documented | by process name, shortcuts only | [no](https://learn.microsoft.com/en-us/windows/powertoys/keyboard-manager) |
| QMK | [permissive hold, hold-on-other-key, Chordal Hold (opposite hand), Flow Tap (prior idle), speculative hold, per-key](https://docs.qmk.fm/tap_hold) | [combos](https://github.com/qmk/qmk_firmware/blob/master/docs/features/combo.md), macros, layers (`LT`/`LM` [reach only 0–15](https://docs.qmk.fm/feature_layers)) | no host awareness | the keyboard itself |
| ZMK | [4 flavors, require-prior-idle, positional hold-tap](https://zmk.dev/docs/keymaps/behaviors/hold-tap) | combos, macros, layers | no | the keyboard itself |
| keymapper | timeouts only ([README](https://github.com/houmain/keymapper)) | chords, sequences, macros | title/class/path contexts | yes; Windows needs a driver |
| xremap | alone-vs-held ([README](https://github.com/xremap/xremap)) | combos, key sequences | yes; app detection limits on GNOME/KDE Wayland | yes |
| input-remapper | n/c | combinations, macros, gamepad/wheel | [community add-on](https://github.com/sezanzeb/input-remapper/blob/main/readme/usage.md) | presets per device |
| KMonad | `tap-hold`, `tap-hold-next`, `-release` ([tutorial](https://raw.githubusercontent.com/kmonad/kmonad/master/keymap/tutorial.kbd)) | layers, multi-tap, shell commands | n/c | one input device per config block |

## 3. Config, reload, GUI, "why did that happen?", recovery

| Tool | Config / reload / GUI | Explain tools | Way out when stuck |
|---|---|---|---|
| kanata | s-expr; reload by key or `kanata msg`; first-party editor n/c, third-party exist ([Kanata Studio](https://github.com/helldio/kanata-studio), [web GUI](https://github.com/oraphiio/Kanata-Web-GUI)) | `--debug`/`--trace` ([args](https://raw.githubusercontent.com/jtroo/kanata/main/src/main_lib/args.rs)); [browser simulator](https://jtroo.github.io/), CLI simulator with JSON; TCP hold/tap events with a `reason` ([guide](https://raw.githubusercontent.com/jtroo/kanata/main/docs/config.adoc)) | LCtrl+Space+Esc, checked before remapping |
| keyd | INI-like; `keyd reload`, `keyd check`; no GUI n/c | `keyd monitor -t`, `keyd listen`, `KEYD_DEBUG` ([man](https://raw.githubusercontent.com/rvaiya/keyd/master/docs/keyd.scdoc)) | Backspace+Esc+Enter |
| Karabiner | [JSON, auto-reload](https://karabiner-elements.pqrs.org/docs/manual/misc/configuration-file-path/); full GUI | [EventViewer](https://karabiner-elements.pqrs.org/docs/manual/operation/eventviewer/): modified or raw events | emergency chord n/c; switch to an empty profile ([issue](https://github.com/pqrs-org/Karabiner-Elements/issues/2649)) |
| AutoHotkey | script; tray Reload | [KeyHistory](https://www.autohotkey.com/docs/v2/lib/KeyHistory.htm), ListLines, ListHotkeys | [tray Suspend/Exit](https://www.autohotkey.com/docs/v2/Program.htm); dedicated chord n/c |
| PowerToys KBM | GUI; applies on Save | n/c | close PowerToys or disable KBM |
| QMK/VIA | C or JSON + flash; VIA edits live | [console/hid_listen](https://docs.qmk.fm/faq_debug), [feature unit tests](https://docs.qmk.fm/unit_testing) | [Bootmagic](https://docs.qmk.fm/features/bootmagic) (also wipes EEPROM) |
| ZMK/Studio | devicetree; Studio edits live, needs unlock key | [USB logging](https://zmk.dev/docs/development/usb-logging) | Studio "Restore Stock Settings" |
| keymapper | text; `-u` auto-reload; tray only | `-v`, "Next Key Info" | Shift+Esc+K |
| xremap | YAML; `--watch=config` | `RUST_LOG=debug`, `--list-windows` | n/c |
| input-remapper | JSON; GTK GUI, Apply to activate | `-d` logs | [Ctrl+Del in GUI, stop command, replug](https://github.com/sezanzeb/input-remapper/blob/main/readme/usage.md) |
| KMonad | own lisp; reload n/c; no GUI n/c | n/c | n/c |

## 4. Documented platform limits

- **Windows LL hook** is [silently removed if the callback is too slow](https://learn.microsoft.com/en-us/windows/win32/winmsg/lowlevelkeyboardproc) (max 1000 ms) and the app cannot tell.
- **Lock / password screens:** PowerToys KBM [does not work on any password screen](https://learn.microsoft.com/en-us/windows/powertoys/keyboard-manager); Win+L and Ctrl+Alt+Del cannot be remapped there.
- **Elevated windows:** hooks need matching privilege ([AHK](https://www.autohotkey.com/docs/v2/FAQ.htm), [PowerToys](https://learn.microsoft.com/en-us/windows/powertoys/keyboard-manager), [keymapper](https://github.com/houmain/keymapper)).
- **Games / anti-cheat:** AHK says [many anti-cheats block it](https://www.autohotkey.com/docs/v2/FAQ.htm); PowerToys [advises against use in games](https://learn.microsoft.com/en-us/windows/powertoys/keyboard-manager). Interception is reported [blacklisted by Vanguard](https://github.com/KovaaK/InterAccel/issues/35) (community report, current state n/c).
- **Interception** also [stops working after many sleep or replug cycles](https://raw.githubusercontent.com/jtroo/kanata/main/docs/platform-known-issues.adoc).
- **Per-device on Windows:** PowerToys [knows of no API](https://learn.microsoft.com/en-us/windows/powertoys/keyboard-manager); keymapper [needs a driver](https://github.com/houmain/keymapper). A pure-hook keyrx very likely cannot honour per-device rules there.
- **macOS:** Karabiner EventViewer [cannot see keys under Secure Keyboard Entry](https://karabiner-elements.pqrs.org/docs/privacy/); effect on remapping n/c. kanata offers [releasing the grab on screen lock](https://raw.githubusercontent.com/jtroo/kanata/main/src/main_lib/args.rs).
- **Wayland:** evdev remapping is compositor-independent ([keyd](https://github.com/rvaiya/keyd)); app detection is not ([xremap](https://github.com/xremap/xremap), [keymapper](https://github.com/houmain/keymapper)). Unicode output is [inconsistent on Linux](https://raw.githubusercontent.com/jtroo/kanata/main/docs/platform-known-issues.adoc).

## 5. Key-log privacy statements

| Tool | What is published |
|---|---|
| Karabiner | [Explicit policy](https://karabiner-elements.pqrs.org/docs/privacy/): keystrokes never collected or sent; only update checks leave the Mac |
| PowerToys | [Data page](https://raw.githubusercontent.com/microsoft/PowerToys/main/DATA_AND_PRIVACY.md): KBM telemetry counts remap use; optional, off by default; keystroke wording for KBM n/c |
| kanata | No policy found; key events over TCP need [`danger-tcp-allow-keylogging`](https://raw.githubusercontent.com/jtroo/kanata/main/docs/config.adoc) |
| keyd | [Socket access = privileged](https://raw.githubusercontent.com/rvaiya/keyd/master/docs/keyd.scdoc); no policy found |
| input-remapper | [Warns to check debug logs for private data](https://github.com/sezanzeb/input-remapper/blob/main/readme/usage.md) |
| AHK, QMK, ZMK, keymapper, xremap, KMonad | n/c |

## 6. Conclusions

### (a) Where keyrx could win

No item here is a proven gap; each is "not found in rivals' docs" and narrow.

1. **A first-party "explain this key" trace.** Target: physical event → device → active layers/locks → matched rule (source line) → tap/hold decision, the deciding key and timing → output; live and replayable. Rivals have pieces: kanata gives a [hold/tap `reason` but not the other key, behind a keylogging opt-in](https://raw.githubusercontent.com/jtroo/kanata/main/docs/config.adoc), plus a [simulator with JSON output](https://github.com/jtroo/kanata/releases); Karabiner shows [events, not rules](https://karabiner-elements.pqrs.org/docs/manual/operation/eventviewer/); keyd [shows keys and layer state](https://raw.githubusercontent.com/rvaiya/keyd/master/docs/keyd.scdoc). The full chain was not found anywhere.
2. **Record a real mistake, replay it against an edited config, keep it as a regression test.** Simulators take [scripted or recorded sequences](https://jtroo.github.io/); a capture-to-test loop from the daemon was not found. QMK says [full keymap integration tests are not yet possible](https://docs.qmk.fm/unit_testing).
3. **One official GUI + daemon on all three OSes.** Karabiner's is [macOS only](https://github.com/pqrs-org/Karabiner-Elements), input-remapper's [Linux only](https://github.com/sezanzeb/input-remapper), PowerToys [Windows only](https://learn.microsoft.com/en-us/windows/powertoys/keyboard-manager); kanata's editors are young third-party projects (e.g. [v0.2.1 with physical remapping unverified](https://github.com/helldio/kanata-studio/releases/tag/v0.2.1)). This window is closing.
4. **A stated, testable privacy guarantee** (no key content on disk or socket by default). Only [Karabiner](https://karabiner-elements.pqrs.org/docs/privacy/) has a clear one among those checked. A trust feature that supports 1 and 2; recordings must be opt-in and local.

**Not differentiators:** cross-platform text config ([kanata](https://github.com/jtroo/kanata), [keymapper](https://github.com/houmain/keymapper), [KMonad](https://github.com/kmonad/kmonad) have it); a browser/WASM simulator ([kanata has one](https://jtroo.github.io/)); 255 custom modifiers (no evidence of demand); compiled `.krx` (no rival evidence that users gain from it; keep only if keyrx measures a benefit).

### (b) What keyrx should stop doing

- **Competing on tap-hold by inventing.** Adopt the settled vocabulary: permissive hold, hold-on-other-key, opposite-hand, prior-idle, per key ([QMK](https://docs.qmk.fm/tap_hold), [ZMK](https://zmk.dev/docs/keymaps/behaviors/hold-tap), [kanata](https://raw.githubusercontent.com/jtroo/kanata/main/docs/config.adoc)).
- **Chasing programmable-keyboard users** with deep layer machinery: firmware remaps with no host privileges or host limits and now has [live GUI editing](https://zmk.dev/docs/features/studio). Target laptop and ordinary keyboards.
- **General scripting/automation** (launchers, window control): [AutoHotkey](https://www.autohotkey.com/docs/v2/Hotkeys.htm) and PowerToys own it. Rhai should stay a config generator, never runtime logic in the hook path ([timeout risk](https://learn.microsoft.com/en-us/windows/win32/winmsg/lowlevelkeyboardproc)).
- **Writing its own macOS driver:** reuse the Karabiner virtual HID driver, as [kanata](https://github.com/jtroo/kanata) and [keymapper](https://github.com/houmain/keymapper) do.
- **Promising** games, lock-screen or per-device support on a Windows hook (section 4).
- Consider dropping the custom binary format and the separate "locks"/255 limit as user-facing concepts (judgement, not evidence).

### (c) Table stakes keyrx lacks or may lack (verify against source)

| Item | Precedent |
|---|---|
| Built-in emergency exit that runs before remapping (keyrx: on Linux only, `platform/linux/emergency_stop.rs`) | kanata, keyd, keymapper (section 3) |
| Safe reload: validate first, keep old config on error, no stuck keys | `--check`/`keyd check`; [QMK keycode cache for stuck keys](https://docs.qmk.fm/ChangeLog/20261129) |
| Hook-removal detection/recovery on Windows | [Microsoft](https://learn.microsoft.com/en-us/windows/win32/winmsg/lowlevelkeyboardproc) |
| Tap-hold refinements listed in (b) | QMK, ZMK, kanata |
| Chords/combos and macros | kanata, keyd, QMK, Karabiner |
| Per-app rules (with honest Wayland limits) | Karabiner, keymapper, xremap |
| Key monitor showing names and device IDs | keyd, keymapper, Karabiner |
| Running without full root on Linux, documented | [xremap](https://github.com/xremap/xremap), [kanata](https://github.com/jtroo/kanata) |
| macOS: guided permissions, driver approval, release on lock | [Karabiner](https://karabiner-elements.pqrs.org/docs/getting-started/installation/), [kanata](https://raw.githubusercontent.com/jtroo/kanata/main/src/main_lib/args.rs) |
| A privacy statement, and an authenticated local UI/socket (key data is sensitive) | [keyd](https://raw.githubusercontent.com/rvaiya/keyd/master/docs/keyd.scdoc), [Karabiner](https://karabiner-elements.pqrs.org/docs/privacy/) |

## 7. Open items

- Absence claims (explain trace, capture-to-test) rest on docs only; rival source and issues were not searched exhaustively.
- n/c: emergency exit for Karabiner, xremap, KMonad; KMonad's current macOS driver and Windows limits; VIA's current release cadence; secure-input effect on remapping; current anti-cheat behaviour.
- keyrx's actual features were not inspected.
