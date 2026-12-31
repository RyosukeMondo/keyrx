# keyrx on macOS

Crate `next/os-macos`: the same host, engine, profiles, trials, recorder, CLI and protocol as on Linux (`21-linux-host.md`). Only what follows
differs. Everything here works without a fee, without an application to Apple and without a driver.

For a regular installation, see [KeyRx Menu and setup (Japanese)](../../next/os-macos/tools/menu/README.ja.md).
The menu starts at login independently of the service. With the JIS Dvorak example, a user confirmed that
holding left Command while pressing W and E, then releasing Command and pressing W and E again, typed
`09ao` on a USB keyboard. This covers one physical setup. The broader trial below still applies.

## What is used, and why

| Seam | Used | Permission | Not used, and why |
|---|---|---|---|
| keys in | `CGEventTap` of the session, active, in front of the others | Accessibility | a tap at the HID level needs root |
| keys out | `CGEventPost` | the same | a virtual keyboard needs DriverKit |
| which keyboard | the number that macOS writes into each event (field 87), looked up in the HID event system | none | `IOHIDManager`: needs Input Monitoring, too. It is plan B if the number is missing *(trial)* |
| keys without a good code | `UserKeyMapping`, what `hidutil` sets | none | |
| program in front | `GetFrontProcess` and `NSWorkspace` | none | window titles need Screen Recording |
| locked, asleep, passwords | session dictionary, two clocks, `IsSecureEventInputEnabled` | none | |

**DriverKit, later.** A virtual keyboard and rules at the password field need a system extension: a paid membership of Apple's developer program, an
entitlement that Apple grants on request, and a signature. `IOHIDManager` can seize a keyboard for itself, but only as root, and then something
has to send the keys: the same driver. Nothing of this was bought, asked for or signed.

## Processes and threads

```
 keyrx run            watchdog: no tap
   |  life: a byte in every round, on a pipe      ^ memory both can see: which keys keyrx holds down,
   |  start, stop, kill                           | and a counter of the watchdog
   v                                              v
 keyrx worker
   +- tap thread      only the tap: queue the key, answer
   +- loop            Os trait: queue -> engine -> CGEventPost
   +- socket threads  ~/.local/state/keyrx-next/control.sock  <- CLI, app
        +- keyrx read-profile   (a script, in a process of its own)
```

- **While keyrx is on, the tap stops every key of a taken keyboard**, and the loop sends all of them again, changed or not, so they stay in order.
- **Keys made by programs pass untouched**: ours (marked) and those of others. So keys of Screen Sharing, a remote control or a text expander
  are not changed by rules.
- **Modifiers.** macOS writes into each event which modifiers are down, left and right apart. keyrx works them out from the keys that it holds and those
  that pass, and corrects clicks and scrolling, too: Command by a rule with a real click is a Command-click.
- **Repeat** is made by keyrx with the delay and the speed of the System Settings. Repeats of the hardware are swallowed.
- **CapsLock** says to nobody how long it is held. While keyrx has the keyboard it is borrowed as F20; a rule that gives CapsLock switches the lamp.
  変換, 無変換 and カタカナひらがな of a Japanese PC keyboard have no code at all and are borrowed as F19, F18 and F17. What the user has set with
  `hidutil` or under "Modifier Keys" stays. The borrowed keys are given back at pause, stop, crash, the next start and while macOS hides keys; a restart
  of the Mac clears them, too. A second keyrx of the same user leaves them alone.
- **On a keyboard with rules, CapsLock is borrowed also if no rule names it.** Then keyrx switches the lamp itself, so the setting of macOS that changes the input source with
  CapsLock does not work while keyrx is on. Use a rule instead, such as `CapsLock = "Hangeul"`.
- **Key names.** 英数 is `Hanja` and かな is `Hangeul`: the same USB codes have these names on Linux and Windows.
- **Out of sight** (locked, another user, sleep, a protected password field): releases can be missed there. The loop then acts as if the keyboards were
  unplugged and plugged in again, releases what it held, and once more when it sees again. It looks 4 times a second.

## Passwords (Secure Input)

While a program protects what is typed, macOS gives keyrx no keys, and that is right. Rules stop, keys type as they are printed, and `keyrx status`
and the window say it with the name of the program. Some programs forget to end it: then quit and open that program. Between two looks (at most
250 ms) a key may already be hidden while status does not say it yet, and for that moment CapsLock does nothing.

## Layers of safety

| | Layer | When |
|---|---|---|
| 1, 2, 5, 6 | emergency keys and pause; trial; three crashes; release at stop | in the host, as on Linux |
| 3a | the tap lets every key pass when the loop has not fetched one for 1 s | the loop hangs |
| 3b | watchdog: no byte for 2 s, the worker is ended | anything in the worker hangs |
| 3c | the worker ends when the watchdog ends or stands still for twice as long | the watchdog is killed or hangs |
| 4 | macOS removes the tap with its process; **the watchdog releases the held keys and gives borrowed keys back** | the worker crashes or is killed |
| 7 | a tap that macOS switched off is switched on again, and status counts it | macOS found it slow |
| 8 | the tap goes when the permission is taken away: at the next look, 250 ms at most after macOS says so | a tap without permission can hold up all typing |

- **Permission taken away while a rule holds a key**: macOS takes no release from keyrx any more. Press and release the real key once *(trial)*.
- **Nothing asks for a permission.** keyrx only looks whether it has it. Without it no tap is made and no key is sent. A worker started before the grant can keep reporting a denial. After granting access, use the menu to request a single guarded restart if the device still fails.
- **Nothing is recorded** unless somebody asks and confirms on the keyboard, as on Linux. No part of the service can reach the network.
- Beside Karabiner-Elements, kanata, KMonad, Keyhac, ⌘英かな, BetterTouchTool or the old keyrx the mode is `standing_by`.
- One service for each user (a lock in the folder that macOS gives this user for temporary files).

## Not possible without a driver

- Any rule in a password field, on the lock screen and at sign-in.
- Rules in programs that read the keyboard below the tap (some games, virtual machines, Karabiner's own driver).
- Sending 変換, 無変換, カタカナひらがな, F21 to F24, and the keys Undo, Cut, Copy, Paste: macOS has no code for them. As keys to press they work, where the
  keyboard has them.
- A rule for `fn`/🌐: it passes and counts as held.
- F13, F14 and F15 of a PC keyboard are PrintScreen, ScrollLock and Pause for keyrx: macOS gives both the same code.
- The window asks about changes that are not applied at ⌘Q and at its red button, not when the Dock or a logout ends it.
- The same modifier on two keyboards, one of them held since before keyrx took them, can stay down for a program until the next key.
- Keys that no name fits (brightness, Mission Control) pass.

## Permission and signature

macOS remembers a program by its signature. Without a certificate `tools/bundle.sh` signs ad hoc, and **every new build needs the permission again**: remove
"keyrx service" from the list and add it once more. With `bundle.sh FOLDER IDENTITY` and any fixed certificate it stays. Started from a terminal, the
permission belongs to the terminal and so to everything in it: use the app.

`keyrx autostart on` writes `~/Library/LaunchAgents/local.keyrx.service.plist`, `off` removes it.

## Tests

| What | How |
|---|---|
| the same settings files give the same keys at the same time as on Linux and Windows | `tests/same_result.rs`: every key of 9 scripts of hands, three pretend computers |
| left and right modifiers, 英数/かな/JIS signs, repeat, sleep, lock, Secure Input, permission taken away, borrowed keys | `tests/whole.rs` and `tests/letting_go.rs`, on a pretend Mac |
| two keyboards, two keyrx, a keyboard that has just come | `tests/several.rs` |
| killed and frozen workers and watchdogs | `tests/processes.rs`, real processes, pretend keyboard |
| key codes, flags | against the tables of macOS itself, `src/macos/event.rs` |
| the window | `pnpm check`, `cargo test -p keyrx-app-core`; keys in a real WKWebView by hand |

`cargo test -p keyrx-os-macos`. No test taps, sends or asks for anything.

**A key goes out on Windows and not here:** Win+L and the right Alt differ on purpose (`29-windows-host.md`), and the keys above that macOS lacks.

## The trial with real keys

`tools/trial`, with the steps in `README.ja.md`: `start.command`, `status.command`, `stop.command`; it ends by itself after 10 minutes. `tools/trial/pack.sh FOLDER`
puts all of it, the app and the guide as a page (`scripts/guide.py`) into one folder. It answers what
nothing here can:

- [ ] that `keyrx devices` lists the keyboard by its name
- [ ] whether real events carry the number of their keyboard (`keyrx status` says so if not)
- [ ] that `stop.command` finds CapsLock given back: what `hidutil` prints for a real keyboard was never seen
- [ ] CapsLock held and tapped, its lamp; left and right Command
- [ ] JIS signs, 英数 and かな with an input method
- [ ] repeat, a password field, lock and unlock, sleep
- [ ] ⌘Q in the window with a change that is not applied
- [ ] that the permission given to a running service is noticed, and one that is taken away
- [ ] pause while CapsLock or 変換 is held: its code changes then
- [ ] left Shift held on two keyboards; a keyboard switched on while typing
