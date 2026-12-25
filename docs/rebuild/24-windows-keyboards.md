# Windows: rules per keyboard

The owner requires them. State of the facts: 2026-12-25.
**C** = confirmed in a primary source, **R** = reported by somebody else, **NF** = not found, *I* = our inference.

## Answer

**A very small driver that only marks each key with its keyboard; the normal hook does everything else.**

```
 keyboard --> [marking driver] --> Windows --> [hook of keyrx] --> rules --> SendInput
               writes a number                  reads the number
               changes no key                   in dwExtraInfo
```

| Stage | What | Per keyboard |
|---|---|---|
| 1 | keyrx without a driver, for every day | no: rules for all keyboards work, rules for one are off, and keyrx says so |
| 2 | the same keyrx; the user who wants it installs `kbdaddid`, a signed driver of another maker | yes, for 3 USD a quarter or 30 USD once per PC, paid to its maker |

Our own marking driver (document 27) is only for tests in a virtual machine (owner, 2026-12-25, document 17).

- Without a mark, only the rules for that one keyboard are off, and their line numbers are told; all others work. It never guesses.
- The mark is an interface, not a product: another driver can take the place of this one, and nothing else in keyrx changes.
- **Gives up:** sign-in and UAC screens; administrator windows unless keyrx runs elevated; games keep the limits of
  every hook. A kernel driver, a restart to install it, and a payment to a small maker (stage 2 only).

**Measured on the owner's PC (second run, below): 0 of 52 strokes were known while the hook waited.** Windows tells Raw Input
about a key only after the hook has let it go. So waiting cannot work, however long, and the driver is needed.

## a. Hook and Raw Input, no driver

| Fact | |
|---|---|
| The hook has no field for the keyboard; Raw Input has (`hDevice`) | C [hook structure][khs], [Raw Input][raw] |
| The hook is called when an event "is about to be posted into a thread input queue" | C [Microsoft][llkp] |
| Whether `WM_INPUT` comes before or after the hook | **NF** at Microsoft |
| The hook gets a key "1 to 10 ms before Raw Input would get any key" (Windows 11, a few keys sent by `SendInput`, not typed) | R [Mechvibes][mech], the only number found |
| The low-level hook "runs *before* Raw Input, so it can't know the device yet" | R [Macro-Pad][pad] |
| A key the hook stops makes no `WM_INPUT` | R [CodeProject][cp] and [AutoHotkey forum][ahk] (seen only as search excerpts, the pages did not open); R this repository, commit `5eb52cdc`. For the **mouse** the opposite is reported: [leech][leech] |
| Raw Input can stop a key | NF; `RIDEV_NOLEGACY` acts "for the application" that asks: C [Microsoft][rid] |
| PowerToys: "We aren't aware of an API where we can see the input and which device it came from" | C [Microsoft][pt] |

`docs/architecture/windows-event-flow.md` says the opposite about the order and quotes Microsoft for it. The five pages
on Raw Input and hooks do not contain that sentence. It is wrong until measured.

| Method | Fails because |
|---|---|
| Wait in the hook for Raw Input | the message is made only after the hook returned (**measured**, second run) |
| Stop all keys, send again when Raw Input names the keyboard | a stopped key gives no Raw Input (R) |
| Look at the last keyboard and guess | wrong at every change; learns nothing from keys it stops (numbers below) |
| `WH_KEYBOARD` in a DLL inside every program (HIDMacros, LuaMacros, Macro-Pad) | the order is right, but: not in administrator windows; games reading Raw Input see the key; Store apps may refuse it; "Kernel anti-cheat … flags" it (R [Macro-Pad][pad]). Modifiers and Win are already handled by Windows then (*I*) |

Common to every hook: it is "silently removed" after at most 1,000 ms ([C][llkp]); two equal keyboards have different
handles, a replugged one gets a new handle; sent keys have no keyboard. Bluetooth, RDP and sleep: NF, in the test below.

### Simulated, not Windows

`cargo run --release -p keyrx-os-windows-probe --example simulate`; 100,000 presses per cell, seed 1. The real matching code, made-up typing.
Column 1 to 3 suppose that Raw Input comes *while* the hook waits, which the reports deny. Share of presses given to the
wrong keyboard:

| Raw Input late by (mean, random) | waits up to 0.5 ms | 2 ms | 10 ms | 10 ms, 1 % lost |
|---|---|---|---|---|
| one person, changes every 200 keys, 1 ms | 0.35 % | 0.08 % | 0.000 % | 0.004 % |
| same, 4 ms | 0.52 % | 0.35 % | 0.04 % | 0.04 % |
| changes every 5 keys, 1 ms | 13.5 % | 3.1 % | 0.001 % | 0.21 % |
| both keyboards at once, 40 keys, 1 ms | 32.0 % | 7.1 % | 0.03 % | 0.56 % |
| both at once, 4 keys, 1 ms | 28.9 % | 6.6 % | 0.19 % | 0.69 % |
| both at once, 4 keys, 4 ms | 43.0 % | 29.3 % | 4.5 % | 5.1 % |

If Raw Input comes only after the key passed, as reported, everything is a guess:

| Keys changed by rules | changes every 200 keys | every 5 keys | both at once |
|---|---|---|---|
| 0 % | 0.59 % | 22 % | 53 % |
| 50 % | 1.0 % | 29 % | 51 % |
| 100 % | never known | never known | never known |

## b. Drivers that exist

| Driver | Takes a keyboard by device | State, licence, cost |
|---|---|---|
| **kbdaddid** (Applet LLC) | marks only: a 16-bit number per keyboard in the upper half of `dwExtraInfo` | C [source MIT][addid]; binary "WHQL-signed", Windows 11, [30 USD once][buy1] or [3 USD a quarter][buy3], one PC each. First public release 2026-08-20. Its maker's PowerToys fork uses it with the plain hook "on real devices" (R [fork][fork]) |
| OpenInputBridge (same maker) | yes, speaks Interception's protocol | C [MIT source][oib]; signed 40 USD or 5 USD a quarter per PC; redistribution 1,000 USD a year for 100 PCs; x64 and ARM64 |
| Interception | yes | see below |
| KbdRAlt | remaps in the kernel, sets per keyboard, also at sign-in | C [AGPL-3.0][ralt], attestation-signed preview of 2026-12-18, 1 star. Not a base for the engine, but proof that one person can get a signature |
| TitanCSA Interceptor | yes | R [closed driver][titan], demo of 1 hour per start, price on request |
| HidHide | no: "Mouse and Keyboard inputs travel through different means" | C [FAQ][hh] |
| ViGEmBus, vJoy, FakerInput | no, output only; ViGEmBus and FakerInput are archived | C repositories; vJoy not checked |
| AutoHotInterception, capsicain, keymapper, kanata's `wintercept` | through Interception | C/R their pages |
| PowerToys | no, hook only | C [Microsoft][pt] |
| reWASD | not checked | commercial |
| kbfiltr | a sample: "filters input for a particular keyboard" | C [Microsoft][kbf] |

**kbdaddid, weak points** (its own documents): the number can be missing, "まれに … 値が0のまま", for example with
Bluetooth; it is a 16-bit hash, so two keyboards can clash; the default follows the USB port, not the keyboard. Its control
device can be opened by every program, so any program can change its (separate) key table. One small maker, 0 stars. We
use only the documented number: nothing of it is copied, linked or shipped, so no licence meets ours (*I*, no legal advice).

**Interception.** Last release 1.0.1, 2017-05-12 (C). "For non-commercial purposes it adopts LGPL for the library", drivers
may be passed on "once communication with drivers happen solely by use of the library" (C [README][int]). AGPL users may
use a program commercially, so we cannot promise that together (*I*). Every reconnect takes a new number; after ten
the keyboard is **dead until a restart** (R [issue 25][int25], [measured again in 2026][oib1]). FACEIT lists it as
forbidden (R [FACEIT][faceit], from our earlier research; the page did not open this time); Easy Anti-Cheat refuses it (R [202][int202]). Signature on today's Windows 11: not looked
at. Microsoft's block list: the page does not name it; the list itself was not checked. **Rejected.**

**Anti-cheat.** In a test by its maker, one game with Easy Anti-Cheat refused OpenInputBridge and started with kbdaddid
installed (R [issue 14][oib14]). Official statements about marking drivers: NF.

## c. Own driver

| Fact | |
|---|---|
| Windows 10 1607 and later loads new kernel drivers only when "signed by the Dev Portal" | C [Microsoft][policy] |
| The portal needs an organisation's account, a legal contact and an EV certificate; individual submissions may then use a normal certificate | C [register][reg], [certificates][certs] |
| Without HLK tests ("attestation"): "indicates that Windows trusts the driver" | C [Microsoft][offer] |
| **"Beginning in the second half of 2027, production drivers … must pass Hardware Lab Kit (HLK) testing"**; new partners get no attestation by default; installed drivers keep working; what Windows will do with others "is still being defined" | C [Microsoft, 2026-12-18][dec18] |
| Since April 2026 Windows drops trust in old cross-signed drivers, after 30 days, 250 hours and 3 restarts without a finding | C [policy][wdp]; it does not mention attestation |
| HLK needs two PCs, one test server and one test PC, which may not be virtual | C [Microsoft][hlk] |
| A keyboard filter has about 20 HLK tests, declared as `System` 69 | R [OpenInputBridge][oib] |
| From the first commit (2026-07-25) to the signed release (2026-09-17): 8 weeks, by a firm with experience | R same |
| EV certificate: 349 USD for one year, less for longer | R [SSL.com][ssl], undated page; another seller 287 USD |
| EV for a person: only as a registered sole proprietor, with a notarised form | R [SSL.com][sole]; for Japan NF |
| Fee for submissions: none since 2014 | R old notice, today NF |
| SignPath gives free certificates to open source | C [terms][sign]; EV or kernel drivers: NF. It cannot replace the portal |
| Rust: "not yet recommended for production use" | C [windows-drivers-rs][wdrs]. Write this one in C, from the documentation |
| ARM64 takes only Microsoft-signed catalogs | C [Microsoft][pnp] |

**Smaller driver that only marks: yes.** `KEYBOARD_INPUT_DATA`, which every keyboard driver hands up, has a field
`ExtraInformation` ([C][kid]). A filter below `kbdclass`, where kbfiltr sits, can fill it. That it arrives in the hook's
`dwExtraInfo` is R (kbdaddid; ReactOS does the same), not written down by Microsoft. No reading, no stopping, no
sending, no control device: if keyrx dies, the keyboard types as before.

**User-mode driver (UMDF).** Not as a filter under `kbdclass`: it hands over the address of a kernel function (*I*).
Possible is a UMDF driver *in place of* Windows' own USB keyboard driver, as [DsHidMini][ds3] does for a game controller:
no kernel code of ours, and on x64 a catalog signed by a normal certificate is enough (C [Microsoft][pnp]). But only
USB, one entry per model, and we would answer for the whole keyboard. **Plan B** if the portal refuses us.

**VHF** (a virtual keyboard for output) works "only in kernel mode" (C [Microsoft][vhf]). It would let output look like a
real keyboard; not needed for this question.

**Lock-out.** A filter for all keyboards that does not load can leave no keyboard at all, also at sign-in; Safe Mode may
not help (R [KbdRAlt][rec]). Needed: installer checks the signature before it registers the filter, keeps the old
list, makes a restore point, removes both together, and says before the restart: on-screen keyboard at sign-in, then
the uninstaller. Tested on a spare PC first.

## d. What the present code does

It does **not** guess the keyboard; `13-design-os.md` said so by mistake. Read, not run.

| Fact | Where (`keyrx_daemon/src/…`) |
|---|---|
| The hook sends keys without a keyboard | `platform/windows/key_blocker.rs:230-241` |
| The keyboard messages of Raw Input are read and thrown away; only plugging in and out is used | `platform/windows/rawinput/window.rs:157-167` |
| The function that would name the keyboard is called by tests only | `rawinput/mod.rs:158-172` |
| So only a block for `*` applies; a rule for one keyboard never does | `keyrx_core/src/runtime/remapper.rs:178-185, 294-299` |
| Yet its keys are stopped on every keyboard | `platform/windows/platform_state.rs:61-65` |
| And a stopped key without a rule is not sent again. **Result: a profile with a rule for one keyboard makes that key dead on all of them** (from reading) | `daemon/event_loop.rs:618-628` |
| The hook shares its thread with engine and tray, which sleeps 1 ms per round: every key of the PC waits for it | `daemon/platform_runners/windows/message_loop.rs:79-109` |

- History: `e427a955` (2026-01-28) tried hook for stopping and Raw Input for naming; `5eb52cdc` (2026-02-18) gave up because
  stopped keys did not reach Raw Input. That is our own evidence for section a.
- The test `e2e_windows_multidevice_test.rs:26` calls the unused function with made-up messages. It passes while the feature
  does not exist. No test types on two keyboards. The Windows tests do not run in CI (`ci.yml.disabled`).
- For the new code: the hook on its own thread; what is stopped is decided by the same call as what is sent.

## e. Other ways

| Way | Verdict |
|---|---|
| Open the keyboard as HID | "The system opens all keyboard and mouse collections for its exclusive use" (C [Microsoft][hidc]) |
| `Windows.Devices.HumanInterfaceDevice` | keyboards are excluded (C [Microsoft][whid]) |
| GameInput | reads keyboards; stopping a key: NF |
| Windows' own scan code map | "It isn't currently possible to create a map on a per-keyboard basis" (C [Microsoft][map], old page) |
| WinUSB on the keyboard, set up like Zadig does | no kernel code; needs a signed catalog (C [Microsoft][wusb]). But the keyboard is dead whenever our service is not running, at sign-in too; no Bluetooth, no built-in keyboard. Fit for a second macro pad only. Rejected |
| Adapter between keyboard and PC, e.g. [HID Remapper][hidr] | works everywhere, sign-in and games too; one device per USB keyboard. Good advice for games, not a feature |
| Rules in the keyboard's own firmware | same, if the keyboard can |

## Comparison

"Hook limits" = administrator windows only if keyrx runs elevated, no sign-in, some games.
Our cost: EV certificate only; the yearly sum in Japan is not checked.

| Way | Right keyboard | Reach | User does | Our money a year | Our work | Lock-out | Anti-cheat | Licence |
|---|---|---|---|---|---|---|---|---|
| No driver, guess | 47-99 % simulated | hook limits | nothing | 0 | small | low | hook only, NF | clean |
| DLL in every program | good in normal windows (R) | less than a hook | nothing | 0 | middle | low | bad (R) | clean |
| Interception | yes, until 10 reconnects | elevated, not sign-in | install, restart | 0 | middle | **high** | forbidden (R) | conflict |
| OpenInputBridge | yes | elevated, not sign-in | pay, install, restart | 0 | middle | middle | EAC refuses (R) | clean if the user buys |
| **1. kbdaddid + hook** | yes, clash or no number possible | hook limits | pay, install, restart | 0 | **small** | low to middle | one game started (R) | clean |
| **2. own marking driver + hook** | yes | hook limits | install, restart | about 290-350 USD | middle; HLK, second PC | low to middle | NF | clean |
| Own driver with all rules | yes | also sign-in | install, restart | same | large | high | NF | clean |
| UMDF in place of the USB driver | yes, USB only | also sign-in (*I*) | install per keyboard | 0 to 350 USD | large | middle | NF | clean |
| WinUSB | yes, USB only | hook limits | per keyboard | certificate | middle | **high** | NF | clean |

## Test at the PC

`keyrx-os-windows-probe.exe` answers one question: is the keyboard known while the hook waits? How to run it:
`next/os-windows-probe/使い方.md`. `tools/build.sh` there builds it, checks it and puts program, SHA-256 and text into
`~/.local/share/keyrx-rebuild/windows-probe/`.

| Result, on the worse keyboard, within 5 ms | Then |
|---|---|
| 99.9 % or more | no driver: wait in the hook. This document is overturned |
| 5 % or less, and Raw Input came later | as expected: a driver |
| in between | the file gives the shares and a likely reason |

### First run (2026-12-25, Windows build 26300): no result, but a finding

Two keyboards "USB" were named and 0 strokes counted. Naming happens only for a Raw Input message with a real keyboard
while our window is in front. So focus, registration and Raw Input worked; **the hook side alone was empty**.

> **Rule for keyrx: the process with hook and Raw Input must never own a visible window.** Windows does not call a low-level
> keyboard hook while the window in front belongs to a process that registered Raw Input for keyboards. R, two independent
> reports: [WacOS][wacos] (Windows 11, "every" such hook of the session; cured by a second process) and [tff2][tff2]
> (Windows 11 VM; works again as soon as another program is in front). NF at Microsoft. Not yet confirmed on the owner's PC:
> the second run will show it.

| Possible cause | For | Against | Second version tells by |
|---|---|---|---|
| **Hook silent for our own window** | two reports; the first version had exactly this shape; put into Wine by hand, it gives the owner's file byte for byte | no word of Microsoft | two processes: hook counts now. If not: "hook never called" |
| yamy stops keys and sends them again | yamy ran; it does this ([yamy][yamy]); we did not count sent keys | a newer hook is called first; stopped keys give no Raw Input (R), yet two real keyboards were named | sent keys are counted apart; yamy is asked to be ended |
| TeamViewer sends the keys | it ran | then no real keyboard would be named | same count |
| No usable scan code | was dropped without a count | then Raw Input's codes are odd too; both keyboards, all letters | count "unusable" |
| Counts busy | was dropped without a count | 1 ms of patience, for every key | count "busy" |
| Typed outside the steps | naming did not depend on the step | 2 x 20 s with a visible countdown | counted per step, check page |
| Hook removed by Windows for being slow | happens | it never ran once | hook called: 0 or not |

### Second version

Two processes of the same file. The one with the window has neither hook nor Raw Input. It starts the other, which has both
and only a message window that can never be in front. Between them lies unnamed shared memory with counts and states. Before
the measurement a check wants keys from both keyboards in both views; if they do not come within 10 s, the window names the
reason, offers another try and saves a record if asked. Running remappers are named and the person is asked to end them.

**Left out** of the program: stopping keys and sending them again (our own commit `5eb52cdc` says stopped keys give no Raw Input;
if that were wrong, a second way without a driver would exist), a table per key press, elevated windows, sleep, unplugging,
remote desktop. Test those with the first real version.

### What it cannot do, and why

| Claim | Mechanism | Proof |
|---|---|---|
| Tells no key | the number is private to `code.rs`, which cannot print it or give it out; a stroke is overwritten when matched or after 30 ms | `tests/no_key_is_told.rs`: other keys with the same timing give the same bytes in shared memory, on every screen and in both files; a leak put in was found |
| No rhythm of typing | only counts and groups of delays, no time of a press | same file |
| Shows no letter | the window drops every key message and has no input method | Wine |
| Counts only its own window | asks which window is in front. The way out alone is looked for everywhere | count unchanged while keys go to Notepad (Wine) |
| Stops and sends no key | the hook always hands on; `SendInput` is not in the program | `tools/imports.txt` |
| No network | 158 functions of 6 libraries (`user32`, `gdi32`, `imm32`, `kernel32`, `ntdll`, `api-ms-win-core-synch`), all in `tools/imports.txt`; none for network, registry or services | `tools/check_exe.py` fails on any other. In Wine neither process loaded a network library. Limit: `LoadLibrary` is there (C library, Rust), so the list does not exclude loading by name; no such name is in the file |
| Starts only itself | `CreateProcessW` once, with its own path; the job allows no further process | `src/windows/child.rs` |
| Ends no other program | `OpenProcess` is not in the program, and without it no other can be ended | `tools/check_exe.py` |
| Names of other programs stay secret | only names of the list in `remappers.rs` leave the function that reads them | its test |
| Cannot hold the PC up | at most 10 ms per key (Windows' own limit: 300 ms, at most 1,000), only in the measurement; none if the key comes more than 60 ms late; after three troubles never again | tests of `brake.rs` |
| Changes nothing | no installation, `asInvoker`; files only next to itself, never over an existing one | tests of `file.rs`, manifest checked |

### Every way it can end

No key is changed, so none can stay stuck. Windows takes hook and window away with their process. The window holds the measuring
process in a job that Windows ends when the window process is gone. Each process has a guard thread that needs no message and
no lock.

| End | What happens | File | Tried in Wine, not Windows |
|---|---|---|---|
| All steps done | measuring process ends, then the result | result | yes |
| 「止める」, × | measuring process ends (after 1.5 s by force); page "stopped", or all closed | none, but a saved record stays | yes |
| Both Ctrl + Esc | the measuring process ends itself at once, without the window | same | yes, also from another window and with a hanging window |
| 8 minutes after the start | guards end both; cannot be changed | same | yes, 482 s with Wine's own start |
| Window hangs or fails | its guard after 5 s, or at once; the job takes the other | same | yes |
| Hook or Raw Input hangs or fails | guard of the measuring process after 2 s, or at once; the window says so | record if asked | yes |
| Window process killed | job ends the other; if that failed, its guard sees it within 0.1 s | same | yes |
| Measuring process killed | the window says so | record if asked | yes, typing goes on in Notepad |
| Sign-out, sleep | stopped at Windows' message; after a missed one the guards end both | same | **no** |
| Second start | says that it runs already, and ends | none | yes |

Trials: `tools/wine/run.sh`, all at once, 8 min. Wine has one keyboard, calls the hook always and tells Raw Input about stopped
keys, so the build for the trials imitates two keyboards, the silent hook and missing Raw Input. Its delays mean nothing.

### Second run (2026-12-25, 10:30): waiting cannot work

Two USB keyboards, no remapper running, nothing lost: hook and Raw Input both saw all 108 strokes.

| Part | Does the hook hold the key? | Strokes | Raw Input after the hook was called |
|---|---|---|---|
| Check (first keyboard 50, second 6) | no | 56 | 0 to 1 ms, all |
| Measurement (second keyboard) | yes, until Raw Input comes, at most 10 ms (`LONGEST_WAIT`) | 52 | 10 to 20 ms, all |

- **The second keyboard is not slow.** Its 6 strokes of the check took at most 1 ms. The 10 ms are our own wait.
- The hook gave up after 10 ms each time, and only then did Raw Input arrive. Not one of 52 came during the wait. A wait of
  20 ms would give 20 to 30 ms (*I*). This confirms the report of Macro-Pad: the hook runs before Raw Input.
- So a design that waits 10 to 20 ms per key does not feel bad, it **does not work at all**: the wait ends without an answer.
- The program said "cannot decide", because the second keyboard was used in the turn of the first and the turn of the second
  stayed empty. Not repeated: the order is made by Windows, not by the keyboard, and check and measurement differ only in the
  hold. Not measured: the first keyboard with a hold, and more than 52 strokes.

**One way without a driver is left, reported not to work:** stop every key and send it again once Raw Input names the keyboard.
If Raw Input told about stopped keys, no driver were needed. Two reports and our own old commit say it does not, and the order
measured here fits that, but no measurement of ours shows it. It costs one short test, so it is done **before any money is
spent on a driver**, together with the next program that has to run on that PC anyway.

## Two marks, one way in

Read in the public source and README of kbdaddid (commit `9faedbc0`, 2026-09-27; MIT). Nothing of it was built, run or bought, and
no code was taken.

| | ours (`keyrx_mark.h`) | kbdaddid |
|---|---|---|
| Bits 31 to 16 of `dwExtraInfo` | `0x4B58`, always | the number of the keyboard |
| Bits 15 to 0 | the number, 1 to 65535 | left as they were |
| No number | tag missing | upper half 0: not decided yet, or `License` is 0 |
| Where the number comes from | counted since the driver was loaded | 16-bit hash of the instance path (`DeviceIdMode` 0) or of the hardware id (1); the last resort is `0xFFF2` |
| After replugging | a new number | the same, in mode 0 as long as the instance path is the same |
| Two keyboards with one number | never | possible; always for two of one model in mode 1 |
| From number to keyboard | our interface with its property | `IOCTL_KBDADDID_LIST_DEVICES` on `\\.\KbdAddIdControl`: number, hardware id |
| Highest bit | 0 | may be 1: read the lower 32 bits only, whatever Windows puts above |
| Sent keys | no mark; the injected flag decides | the same |

What follows for the one place in keyrx that reads a number:

- **The value does not say whose mark it is**: kbdaddid's number can by chance be `0x4B58`. The driver that is present decides
  (our interface, or their control device), and with both present ours counts for the keyboards that have our interface.
- The reader gives: this keyboard, no mark, or **not sure** (two keyboards share the number). "Not sure" counts as no mark: only
  the rules of single keyboards are off, and keyrx names both. Never a guess.
- kbdaddid has key maps of its own in the kernel. If one is on, keyrx says so, because the hook then sees changed keys.

## Progress (package H)

- Done: comparison; both runs of the probe; answer: a driver.
- Next: the version without a driver; the reader for both marks, tried in the test Windows; the short test of stopped keys before
  a signed build is bought.
- Open: price and conditions of an EV certificate for this owner; whether Microsoft accepts them; how Windows will treat
  attestation from 2027; signature of kbdaddid (its maker says WHQL, not looked at); sign-out and sleep of the probe.

[wacos]: https://github.com/renzyxreal/WacOS/pull/102
[tff2]: https://github.com/guettli/tff2/pull/133
[yamy]: https://github.com/byplayer/yamy
[khs]: https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-kbdllhookstruct
[raw]: https://learn.microsoft.com/en-us/windows/win32/inputdev/about-raw-input
[llkp]: https://learn.microsoft.com/en-us/windows/win32/winmsg/lowlevelkeyboardproc
[rid]: https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-rawinputdevice
[mech]: https://github.com/hainguyents13/mechvibes/pull/212
[pad]: https://github.com/JacksonKary/Macro-Pad
[cp]: https://www.codeproject.com/Articles/716591/Combining-Raw-Input-and-keyboard-Hook-to-selective
[ahk]: https://www.autohotkey.com/boards/viewtopic.php?t=6073
[leech]: https://github.com/rottenvia/leech/pull/54
[pt]: https://learn.microsoft.com/en-us/windows/powertoys/keyboard-manager
[addid]: https://github.com/Applet-LLC/addid
[buy1]: https://applet.gumroad.com/l/tnwvkd
[buy3]: https://applet.gumroad.com/l/hnbxr
[fork]: https://github.com/Applet-LLC/PowerToys-KeyboardManager-MultiKeyboard
[oib]: https://github.com/Applet-LLC/OpenInputBridge
[oib1]: https://github.com/Applet-LLC/OpenInputBridge/issues/1
[oib14]: https://github.com/Applet-LLC/OpenInputBridge/issues/14
[ralt]: https://github.com/Lafnaps/KbdRAlt
[rec]: https://github.com/Lafnaps/KbdRAlt/blob/main/RECOVERY.md
[titan]: https://github.com/TitanCSA/Interceptor-Keyboard-Mouse-READ
[hh]: https://docs.nefarius.at/projects/HidHide/FAQ/
[kbf]: https://learn.microsoft.com/en-us/samples/microsoft/windows-driver-samples/keyboard-input-wdf-filter-driver-kbfiltr/
[int]: https://github.com/oblitum/Interception
[int25]: https://github.com/oblitum/Interception/issues/25
[int202]: https://github.com/oblitum/Interception/issues/202
[faceit]: https://support.faceit.com/hc/en-us/articles/360014237259--Forbidden-driver-error-message-and-blocked-drivers
[policy]: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/kernel-mode-code-signing-policy--windows-vista-and-later-
[reg]: https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/hardware-program-register
[certs]: https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/code-signing-reqs
[offer]: https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/driver-signing-offerings
[dec18]: https://techcommunity.microsoft.com/blog/hardware-dev-center/driver-certification-requirements-are-changing-attestation-signing-for-testing-w/4583417
[wdp]: https://support.microsoft.com/en-US/Windows/Hardware/Drivers/the-windows-driver-policy
[hlk]: https://learn.microsoft.com/en-us/windows-hardware/test/hlk/getstarted/windows-hlk-prerequisites
[ssl]: https://www.ssl.com/products/software-integrity/code-signing/ev/
[sole]: https://www.ssl.com/guide/sole-proprietor-ev-application/
[sign]: https://signpath.org/terms
[wdrs]: https://github.com/microsoft/windows-drivers-rs
[pnp]: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/pnp-device-installation-signing-requirements--windows-vista-and-later-
[kid]: https://learn.microsoft.com/en-us/windows/win32/api/ntddkbd/ns-ntddkbd-keyboard_input_data
[ds3]: https://github.com/nefarius/DsHidMini
[vhf]: https://learn.microsoft.com/en-us/windows-hardware/drivers/hid/virtual-hid-framework--vhf-
[hidc]: https://learn.microsoft.com/en-us/windows-hardware/drivers/hid/keyboard-and-mouse-hid-client-drivers
[whid]: https://learn.microsoft.com/en-us/uwp/api/windows.devices.humaninterfacedevice
[map]: https://learn.microsoft.com/en-us/previous-versions/windows/hardware/hid/keyboard-and-mouse-class-drivers
[wusb]: https://learn.microsoft.com/en-us/windows-hardware/drivers/usbcon/winusb-installation
[hidr]: https://github.com/jfedor2/hid-remapper
