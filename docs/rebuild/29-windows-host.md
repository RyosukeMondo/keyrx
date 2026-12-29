# keyrx on Windows without a driver

Crate `next/os-windows`: the same host, engine, profiles, trials, recorder, CLI and protocol as on Linux
(`21-linux-host.md`). Only what follows differs. Facts marked *(probe)* were measured, see `24-windows-keyboards.md`;
*(real)* was seen on real Windows 11 in the test VM, see "Results on real Windows".

## Processes and threads

```
 keyrx run            watchdog: no hook; a hidden window that hears the end of the session
   |  life: a byte in every round, on a pipe      ^ memory both can see:
   |  start, stop, kill                           | which keys keyrx holds down
   v                                              v
 keyrx worker         no visible window, ever
   +- hook thread     only the hook: queue the key, answer. Highest priority
   +- loop            Os trait: queue -> engine -> SendInput
   +- eyes            hidden window: lock, user switch, sleep, desktop, window in front, keyboards come and go
   +- eye             the name of the program in front, for rules that ask for one
   +- drivers         asks the drivers that mark keys, if there are any
   +- parent          waits for the end of the watchdog
   +- ending          hidden window: the user signs out, the computer is switched off
   +- pipe threads    \\.\pipe\keyrx-next-SESSION-USER  <- CLI, app
        +- keyrx read-profile   (a script, in a process of its own with 1 GB at most)
```

- **While keyrx is on, the hook stops every key that is not injected**, and the loop sends all of them again, changed or not.
  So keys stay in order when the engine has to wait (tap or hold). Injected keys, ours included, pass untouched.
- **Without a driver there is one keyboard for the host**, "All keyboards", with no name a pattern could fit. So `"*"` works and a rule for one
  keyboard is off. Status names its lines and the reason. With a driver see "Keyboard numbers". Nothing guesses.
- **Repeat** comes from the keyboard: when it repeats a key, keyrx presses the key again that it pressed last and still holds, as
  the Linux kernel does for its output.
- **A key pressed before keyrx took over** keeps its release: the hook only stops the release of a press it stopped.
- **A release ends the open press of that key**, whichever keyboard the press was counted to (`gate.rs`). A keyboard can get its number, or lose it, while a
  key is held; then press and release come from two keyboards. The host hears both from the one that had the press. If two keyboards hold the same
  key and the release has no sure owner, it ends both: a hold that ends too early begins again, one that nobody ends stays for ever.
  A press that the programs saw stays theirs until it is released, however long it takes; so a release that was missed costs one stroke without rules.
- **Out of sight** (lock, Win+L, Ctrl+Alt+Del, UAC, user switch, sleep, an administrator window in front): releases can be missed there. The
  loop then acts as if the keyboard were unplugged and plugged in again: layers held by a key end, and keyrx sends the release of everything it
  held. **Windows does not take these releases there.** They arrive when the ordinary desktop is back; until then see "A modifier that stays down".
  keyrx hears of the window in front from Windows, and the loop also looks itself 4 times a second. A new worker looks before anything
  else: `Output::new` cannot be called without the answer.
- **Win+L made by a rule**: Win goes up in the same call as the L, because on the lock screen it is too late. If the hand still holds it, it comes
  down again before the next key. Only by place: on a layout where another key types L (Dvorak) this does not help. Windows does lock at a
  Win+L that keyrx sends for the real keys; Win made by a rule (Alt = Win) with L did not lock and left nothing down *(real)*.

## A modifier that stays down

**What the user sees.** A rule gives Ctrl, Shift, Alt or Win (say CapsLock = Ctrl). The key is held while a window of an administrator comes to the
front, or the lock screen, and is let go there. For Windows Ctrl is still down: letters act as commands, a password is not accepted.

**What helps: press and release the real Ctrl (Shift, Alt, Win) once.** `keyrx status` says it with the name of the key. When the
ordinary desktop is back, keyrx releases it by itself.

It cannot be repaired fully: Windows takes nothing from an ordinary program there. keyrx does not ask for the rights of an administrator and
does not go around that wall.

## Rules for one program

`[[keyboard.when]] app = "firefox"` works. A thread of the worker looks (`Where::Inside`); no second program is needed.

- **The name** is that of the program file without `.exe`; capitals do not matter. `keyrx apps --show` prints it for each window that comes to the front.
  Never the title of a window, and it is written nowhere.
- A program of the Microsoft Store runs in a window of `ApplicationFrameHost`; keyrx gives the name of the program inside (`CalculatorApp`) *(real)*.
- **Windows does not tell of every change** *(real)*: a program that starts and is not let to the front causes the notice then; when the user clicks its window later, no
  notice comes, not of the window, the focus or the mouse. So keyrx takes the notices and also asks 10 times a second. A key within 0.1 s after such a
  click can still get the rules of the program before.
- On the lock screen and in the question for rights no program is in front.

## CapsLock on a Japanese layout

*(real)* The Japanese layout tells a hook that `CapsLock` (英数) went down, as code `F0`, and never that it went up; Raw Input is told nothing either. So a rule
CapsLock = Ctrl could only be a tap. But the layout decides at the press: with Shift it makes an ordinary key of it (code `14`) and **does tell the release**, unless
Ctrl or Alt is down at that moment. It looks at what keyboards and programs send, before any hook.

**How keyrx knows that it is still held** (`caps.rs`): when the hook gets the press, and before Windows goes on, it sends "Ctrl and Alt up, Shift down, CapsLock
down, Shift up". Its own hook stops all of these, so no program gets one and the lamp does not change. If the layout answers with the ordinary code, it has
promised the release, and only then the key counts as held. Whenever a Ctrl or Alt goes down, or another keyboard's CapsLock goes up, keyrx asks again.
Without the promise the key is a tap. **So Ctrl lasts exactly as long as there is a promise**; if one is lost, the press ends at once.

When keyrx sends CapsLock itself (no rule for it, or a rule that gives it), the layout first gets a release, so that programs get 英数 as without keyrx.

| When the release is missed | Ctrl stays down | What ends it |
|---|---|---|
| let go in a window of an administrator | as long as that window is in front | another window in front; or one press of the real Ctrl |
| let go behind the lock screen, Ctrl+Alt+Del, another user | until the desktop is back | the desktop; or one press of the real Ctrl |
| let go while keyrx hangs | until the watchdog ends the worker, 1 to 2 s | the watchdog |
| two keyboards hold it, one lets go | not at all, it can end too early | - |
| anything not thought of | - | the next press of CapsLock |

半角/全角 and ひらがな/カタカナ never tell a release, with no modifier *(real)*: they stay taps.

**CapsLock at the lock screen.** If CapsLock is still held, as the last key pressed, when the screen locks or a window of an administrator comes to the front, it goes on repeating there, where no program can stop it,
and switches CapsLock on. The password is then refused *(real)*; Windows writes "CapsLock is on" below the field. The notice of the lock comes after the
fact and nothing can be sent to that screen, so keyrx cannot prevent it. What helps: press CapsLock (Shift+CapsLock on a Japanese keyboard) once. With Win+L from the
same keyboard it does not happen, because L is the last key then.

**Any other key with a rule** does the same *(read in the review, not tried)*: held as the last key when the screen locks, it repeats there as it is
printed. Space held as Ctrl types spaces into the password field. Status says it while a window of an administrator is in front. Text for the app, beside a rule for a key
to hold, only on Windows: "画面をロックする前に、押しているキーを離してください。押したままだと、パスワードの欄にその文字が入ります。" / "Let go of all keys before the screen
locks. A key that is still held types into the password field."

## Shift with the number pad

*(real, 2026-12-26, build 26300.9457, `vm-tests/27-pad-and-rules.sh` prints it)* With `NumLock` on, Windows moves Shift around keys of the number pad:

| What happens | What the hook gets |
|---|---|
| Shift down, a key of the pad goes down | Shift up, marked as made up (`scan 22a`), then the arrow |
| then any other key moves | first Shift down, marked |
| then the key of the pad goes up | the release, then Shift down **without a mark**, like one of a hand |
| Shift down, the key of the pad only goes up | Shift up (marked), the release, Shift down |
| the same for a key that a program sends, by place or by number | the same, but the last Shift is "injected" and has the `dwExtraInfo` of that key; its release has lost both |
| two releases at once, a real and a sent one | Shift comes back twice |

Windows looks at the Shift of the hand, also when a hook stopped it. Before the repair a Shift from a rule (Space held) stayed down for ever after two presses of 4, seen in real
Windows; and with LShift = X the programs were left with a Shift.

- `sent.rs` takes Shift out itself, before **and** after press and release, all in one call. It asks Windows for Shift and `NumLock` each time and remembers neither.
- Keys of the pad have a mark of their own (`OURS_ON_THE_PAD`), so a Shift that says the same was made by Windows.
- `gate.rs` remembers that a Shift is lifted, and whether the programs saw it. A press without a mark counts as "given back" only within 50 ms after a key of the pad went up.
- A program sees Shift move once more between press and release of the arrow than without keyrx. The keys and the Shift they come with are the same (test 13).

## Layers of safety

| | Layer | When |
|---|---|---|
| 1 | emergency keys, pause | the rules are bad. In the host, as on Linux |
| 2 | trial, "keep it?" | a new profile locks the user out. In the host |
| 3a | the hook lets every key pass when the loop has not fetched one for 1 s | the loop hangs |
| 3b | watchdog: no byte for 1.5 s, the worker is ended | anything in the worker hangs, the hook thread too: when the hook thread does not answer for 0.75 s, the loop ends the worker |
| 3c | the worker ends when the watchdog ends, or stops for 3 s | the watchdog is killed or hangs |
| 4 | Windows removes the hook with its process; **the watchdog releases the keys the worker held** (Windows does not) | the worker crashes or is killed |
| 5 | after 3 crashes in a row no keyboard is used. An end while a slow hook of another program had the key is not counted, 10 times in a row at most | it crashes at every start |
| 6 | everything is released at stop, pause and change | always. In the host |
| 7 | a silent loss of the hook is noticed and it is set again | Windows removed it (a hook that answers too late is removed and nobody is told) |

**A frozen watchdog.** Until the worker notices (it was 7.8 s, now 3.3 s in Wine), keys and rules work as always. What is lost in that time is the second
guard only: if the worker froze too, nobody would end it; Windows itself then passes over the hook that does not answer. After it the keyboard is
plain, and keyrx has to be started again. It is not shorter because a busy PC can hold a process up for a second or two.

**Started again.** `keyrx status` says how often since `keyrx run`, and why the last time.

**A slow hook of another program.** Windows gives a key to one hook after the other, and keyrx waits inside that chain. That time is not counted against the
hook thread; if the whole worker is held up for 1.5 s it is ended and started again, and that is not a crash.

## The pipe, and why it is safe

`\\.\pipe\keyrx-next-SESSION-USER` speaks the protocol of `21-linux-host.md`. Every line below holds alone:

- **Rights**: only this one sign-in of this user (its logon SID) may open it: no other user, no service, no other sign-in of the
  same user. Programs of lower trust (a browser tab, a sandbox) may not even read it.
- **No network**: `PIPE_REJECT_REMOTE_CLIENTS`.
- **A name taken before** gives nothing away: the service does not start then (`FILE_FLAG_FIRST_PIPE_INSTANCE`), and a client asks who made the pipe
  and with how much trust before it says a word. A sandboxed program of the same user (low integrity) can take the name; it is
  refused by its label. So it can keep keyrx from starting, but not listen or answer. The client lets the service only look at who it is, not act as it.
- **As an administrator only from a folder that ordinary programs cannot write to** (`Program Files`, see "In windows of an administrator"), and then the pipe is open to clients
  with the same rights only. Started with these rights from anywhere else keyrx refuses, because every ordinary program of the user could command or replace it. (Where Windows
  makes no difference, with UAC off, it starts.)
- Libraries are loaded from the folder of Windows only (`/DEPENDENTLOADFLAG:0x800`), not from the folder of the program.
- The service asks for the session of every client once more. What a program of the user can do through the pipe it could do without keyrx, too.

## Beside another remapper, and at sign-in

- yamy, nyamy, AutoHotkey, PowerToys Keyboard Manager and others (`remappers.rs`, by name of the program; a script of AutoHotkey made
  into a program of its own by the hidden window that each script has): while one runs, the mode is
  `standing_by`, no key is touched, and `keyrx status` says the name. `keyrx resume` means "use it anyway", for that one, until keyrx ends;
  `run --beside NAME` says it at the start. No other program is ever ended.
- `keyrx autostart on` writes one value into the registry of the user (`HKCU\...\Run`); no administrator. It starts
  `keyrx-background.exe`, the same program without a window for its text. The Task Manager shows it and can switch it off; `keyrx autostart` then says so. The uninstaller removes it.
- For the status there is the app, and the sign in the tray.

## The sign in the tray

`next/os-windows-tray`, program `keyrx-tray.exe`. It sees no key: it starts the service, follows it through the pipe (`Ask::News`) and shows its mode: running, paused, standing by, off.

- **Menu**: pause / go on, read the settings again, open the settings file, start at sign-in, also in windows of an administrator, go back to yamy, quit.
- **First start**: the first profile in `%APPDATA%\keyrx-next\profiles` is used and kept.
- **yamy runs**: it asks, ends yamy after a yes, and remembers how it was started. "Go back to yamy" quits keyrx and starts it again. No file of yamy is touched.
- **The service ends by itself**: the tray releases every key that Windows believes down, and starts it again after 0.3, 2, 5 and 15 s, at most four times in ten minutes; then it stays off and says so.
  This is behind the layers above: the watchdog restarts the worker, and after three crashes in a row no keyboard is used.
- **The emergency keys were pressed, or the keyboard is left alone after crashes**: a notice says so, and that "go on" brings the rules back.

### Showing the settings that are in use: what the service already hands out

Nothing has to be added to the service for this. Definition: `next/host/src/protocol.rs`; examples: `21-linux-host.md`, "rules and why". From the tray: `ask(Ask::Rules)` in
`next/os-windows-tray/src/windows/service.rs`.

| Question | Answer | What is in it |
|---|---|---|
| `Ask::Rules` | `Answer::Rules` | the rules that the service **runs**, not those in the file: `fingerprint`, `layers`, `text` (all rules, written anew as a settings file, without the user's comments) and `blocks`: for each keyboard its rules with `keys` and `place` (`file`, `line` in the **user's own file**) |
| `Ask::Status` | `Answer::Status` | mode, the profile in use with its `fingerprint`, `notes` as sentences |
| `Ask::News` | `Answer::News`, again after every change | the same status; a new `fingerprint` means: ask for the rules again |
| `Ask::Check { profile }` | `Answer::Checked`, or a fault with `problems` | reads the file as it is **now** without using it: every mistake with file, line and message |

- What a key does is in `text`, not in `blocks`. Rule R of block B in `blocks` is the same as rule R of block B when `text` is read (`keyrx_config`, or `next/web` in a page).
- `Ask::Rules` says `no_profile` while none runs.
- **With the rights of an administrator the pipe answers only clients that have them too.** A window with ordinary rights gets nothing then. So the tray has to ask and hand the answer on, and
  a page or port it opens for that must not let ordinary programs command the service.

### In windows of an administrator

An ordinary program gets no keys there. If the user wants it (the menu, or the question at the first start when yamy had these rights), Windows asks once for permission. Then the three programs are copied to
`Program Files\keyrx`, where no ordinary program can change them, and a task "keyrx" of the Task Scheduler starts them at sign-in with the highest rights the user has. Off again
in the same menu: task and copy go, the ordinary one goes on. The installer brings the copy up to date and the uninstaller removes it, both with the permission of Windows.

The settings file stays where the user can write, so an ordinary program can change what the keys type, as it can without this. It cannot start a program through it: the settings have no such word.

### Seen in the test VM, 2026-12-30

Windows 11 (Japanese), keys typed on its keyboard: installation with yamy running as administrator, both answers to the question; typing in ordinary and administrator windows;
an update over a running copy; sign-in after a restart; pause, reading a good and a broken file, quit, start again; Esc for 5 s and both Ctrl with Esc; worker killed (its key released after 4 to 7 ms),
both processes killed (nothing down after 0.5 s, back in less than 1 s), killed again and again (off, plain keys); back to yamy; uninstallation (only the settings file is left).
Rules with `ime = true` in Notepad with the Japanese input method on.

Delay with 542 rules, 120 presses each, half / 90 % / 99 % of the keys within: 1.19 / 1.68 / 2.08 ms paused, 1.61 / 2.45 / 9.5 ms running, longest 2.3 and 24.6 ms. So about **0.4 ms** for an ordinary key.
Of the older VM tests 01, 02, 04, 06, 08, 09, 24 and 25 were run again with this version, without a fault; the others were not.
**Not tried: a real PC**, Windows with two users of whom only one is an administrator.

## Is the input method on?

`ime = true` works for the program in front: the window that has the focus is asked by the thread that looks for the program (`Eye::input_method`), ten times a second.
A window that does not answer at the moment has it as before; while nothing is known, no rule that asks for it applies.

## Not possible without a driver

- Rules for one keyboard. They need an extra driver; everything else works.
- Any rule in an administrator window, on the lock screen, at sign-in and in the UAC question: the hook is not called there. Keys type as
  they are printed.
- Win+L and Ctrl+Alt+Del cannot be changed: Windows takes them before the hook.
- Programs that refuse injected keys (some games) see no key at all while keyrx is on: pause it there.
- **半角/全角 and ひらがな/カタカナ on a Japanese layout** work as a tap, not as a key to hold: Windows never tells that they went up *(real)*.

## Known limits

- **A recording of keys shows no notice of Windows.** The app and `keyrx status` say that one runs; nothing appears on the screen without them (`notice::nowhere`).
- 半角/全角 held for longer than half a second arrives twice, not more: nothing tells a repeat from a second press.
- CapsLock held while the screen locks can switch CapsLock on: see above.
- If keyrx is stopped while a window of an administrator is in front and a key is held, nobody releases it later: press the real key once.
- With a driver: whether the Ctrl that Windows makes up for AltGr has the mark of the keyboard is not known. If not, a Ctrl could be seen too much
  or too little when only some keyboards have rules.
- A remapper that is not in the list and is no script of AutoHotkey is not noticed.
- Three times without power, and never a key used in between, counts like three crashes. Signing out and switching off do not: each process has a hidden
  window for that, because Windows does not tell it to the console of a process that uses keys. Without it three restarts switched keyrx off *(real)*.

## Tests

| Where | What | How |
|---|---|---|
| Linux | all that decides: gate, keys (against the Linux table), output, checks, the whole service on a pretend Windows | `cargo test -p keyrx-os-windows` |
| Wine | the real program: hook, SendInput, pipe, two processes, killed and frozen ones, other remappers, sign-in value | `next/os-windows/tools/wine/run.sh` |
| Windows VM | what Wine cannot show: a hook that Windows removes; windows of an administrator and the refusal to run as one; lock screen, hibernation, user switch; rights, label and
first instance of a pipe; which releases a Japanese layout swallows; real times; any driver.

Every VM test proves its own situation first (keyrx runs, locked, administrator in front, NumLock on, processor busy ...) and else says WRONG or SKIP. It ends with 0
(all right), 1 (a fault) or 3 (something was not tried); `run.sh` shows that and the seconds of each, and ends with 0 only if everything was tried and is right.

`vm-tests/without-keyrx/run.sh` runs all of them against a pretend VM (`vm.py`) in which keyrx does nothing: it is missing, or says "remapping" and changes no key, or
is there and says nothing. **None may pass**; it is part of `cargo test`. It needs no Windows.

The password: 03, 18, 19, 20 and 26 need `KEYRX_VM_PASSWORD`. It is typed only while the sign-in screen itself (`LogonUI.exe`) has the session and none of our
programs that write keys down runs. It goes by standard input, so it is in no list of processes, and into no log. `trial.exe --watch` writes held modifiers only, never another key.

The order in `run.sh`: quick and basic first, then those with a password, those that restart Windows, the hour of load last. All take 33 minutes and the hour.
Seconds of each: next section.

The scripts were compared by reading with `scripts/windows-vm.sh` of `rebuild/2026-12-vm` (e7172add): `copy`, `run`, `run --desktop`, `run --admin-desktop`,
`keys press|down|up|type`, `screenshot`, the keyboards `ps2 kbd1 kbd2 kbd3` and the mark `C:\keyrx-test-vm` are the same there.

**Not tried and without a script**: Remote Desktop, Modern Standby, a keyboard pulled out and put in again, a game.

## Results on real Windows

2026-12-26, Windows 11 Enterprise evaluation, Japanese, **build 26300.10251** in the VM of `vagrant/windows` (KVM on a PC that has other work). Programs built from `ad5da42d`,
all tests one after the other; 16 and 26 after them, on the same programs, because 16 had a fault in the script and 26 was new. The first trials ran on build 26300.9457; Windows updated itself in between.

**Again on 2026-12-26 in the afternoon, build 26300.9457, programs of `6f14693e`, all 30 tests in one run: 29 ok, 0 with a fault, 19 (sleep) skipped, 376 checks.** New in it: 27 number pad with a Shift
made by a rule (104 s), 28 the trial for a real PC (94 s), 29 a keyboard pulled out (60 s), 30 a slow hook set after keyrx (91 s). The hour of load: 0 restarts, 0 of 323 rounds with wrong keys. After a
sign-in keyrx runs within 7 to 13 s here; until then keys are plain. The table is the run before:

| Test | Result | s |
|---|---|---|
| 10 unit tests in Windows | ok | 21 |
| 01 basics | ok | 36 |
| 22 the first key of 30 starts | ok | 204 |
| 21 CapsLock held in five ways | ok | 69 |
| 06 safety | ok | 52 |
| 04 window of an administrator | ok | 51 |
| 13 number pad | ok | 31 |
| 11 what a Japanese keyboard sends | ok | 65 |
| 02 Japanese layout | ok | 35 |
| 05 AltGr, German layout | ok | 23 |
| 14 sticky keys | ok | 38 |
| 15 slow hook of another program | ok | 37 |
| 07 times of the hook | ok | 63 |
| 09 rights of the pipe | ok | 14 |
| 17 a program of low trust takes the name | ok | 43 |
| 23 added delay | ok | 143 |
| 24 no key lost at pause and resume | ok | 54 |
| 25 rules for one program | ok | 46 |
| 03 lock, Win+L, Ctrl+Alt+Del, disconnect | ok | 120 |
| 20 second user | ok | 90 |
| 19 sleep | **skip** | 49 |
| 12 hook lost | ok | 111 |
| 08 sign-in, another remapper | ok | 88 |
| 18 three restarts, three sign-outs | ok | 403 |
| 26 hibernation with a key held | ok | 120 |
| 16 an hour of load | ok | 3659 |

**19 sleep, 26 hibernation.** This VM offers hibernation only, no sleep (S3) and no Modern Standby. Hibernation works: CapsLock held, off, on, signed in: nothing stays down, the
same worker goes on, no crash is counted. For the user that leaves closing the lid of a notebook: **not tried**, and to be tried on a real PC before a release.

**16 load.** All processors at 100 % and the disk busy for 60 minutes: the worker was started again 0 times, 0 of 317 rounds with wrong keys. So the 3 s after which a worker leaves a watchdog
that stands still (`life.rs`) are not too short here.

**All again on 26 December, evening**, with macOS merged and the program for the trial: of 30 tests 24 passed at once and
5 did not; 19 needs a sleep state that this VM has not. The load ran 10 minutes this time (0 restarts, no wrong round). The 5: after 26 the
screen stayed locked, and 27 to 30 fell over that. The test had typed the password onto the picture with the clock, which comes late after a hibernation
(seen in a screenshot); keyrx held nothing. `lib.sh` now waits until that picture is gone. Then 27, 28, 29, 30, 03, 18 and 20 passed, and 26
in 7 of 8 runs: at the sixth hibernation in one session no connection to the VM came back, and what ran after it could not start. The reason is
most likely that of the next paragraph, and then it is not keyrx. Before the repair 26 had failed in 2 of 5.

**All again on 28 December**, with Raw Input (24f0ade7): of 31 tests 22 passed at once, with the hour of load (16) among them, 19 was skipped and 8 did not pass.
With repaired tests and the same product code all 8 passed: 04 six times, 26 four times, 28, 30 three times each, 17 once, 27 once, 29 and 31 twice.

| Test | Why it did not pass | Sure? |
|---|---|---|
| 04 | read `status.txt` while it was empty: 22 of 942 readings were, 4 of 956 after the repair, and it reads again now | likely; nobody kept what it read |
| 17 | waited for a service that is meant not to start | yes |
| 26 | the picture with the clock stayed for more than 10 s after the hibernation | what was seen; **why is not known** |
| 27 to 31 | the screen was still locked after 26 | likely; all passed later |
| 28, second round | the loops of `watch` were never ended: nine of them started `keyrx.exe` every second, and the trial refuses beside another keyrx | yes, counted: 9 before, 0 after |
| 30, second round | one round of three gave no measurement ("stale") on a busy Windows | likely |

**Windows hangs in this VM while it comes back from a hibernation, without keyrx.** From `clean`, with no process of keyrx, hibernated again and again: 18 times
it came back, the 19th time not (26 December, build 26300.9457). It stood at the picture of the start: two screenshots two minutes apart are the same file, the disk had been idle for
147 s, the processors were busy (1.6 of 4), and Windows answered no new connection at all. Vagrant ends the VM after 600 s of that, hence "the VM is off". Old connections were not the
reason: there was one before each of the 19. The failure in the run above looked the same from outside (600 s without an answer, busy processors), but nobody took a picture of it.
Whether Windows, QEMU or KVM is to blame is not known, nor whether a real PC does it. 26 now says SKIP in this case and starts Windows anew for the tests after it.

The delay (23) four times: half of the keys within 1.07 to 1.46 ms with keyrx off, 1.28 to 1.60 on without a rule, 1.23 to 1.50 with one. The
slowest 1 % vary from 2.5 to 338 ms, and up to 88 ms with keyrx off, too: that is mostly the VM.

**Times. The VM is no real PC**: it shares its processors, and its keyboard is made by QEMU.

| | |
|---|---|
| the hook, 4000 events | all within 1 ms, the longest 0.58 ms (earlier runs: 99.6 % and 2.4 to 7.3 ms while the PC was busy) |
| press to window, 600 each in turns, half of the keys within: keyrx off / on without a rule / with a rule | 1.20 / 1.40 / 1.31 ms |
| the same, 90 % within | 1.69 / 1.91 / 1.71 ms |
| the same, the longest | 4.4 / 49 / 16 ms |
| worker killed: its key released | 4 ms |
| loop, hook or hook thread hangs: the keyboard works again | at most 2.5 s |

So keyrx adds 0.1 to 0.2 ms to an ordinary key here; an earlier run gave -0.1 to 0.0 ms, so it is near what this VM can measure. Single keys took up to 49 ms with keyrx and 4.4 ms without; whether that
comes from keyrx or the VM is not known.

**What real Windows showed, and Wine and the pretend Windows had not.** Each is a case of the pretend Windows or a VM test now.

- Three restarts of Windows counted as three crashes, and keyrx switched itself off. Repaired; 18 proves it.
- CapsLock as a key to hold did not work at all on the Japanese layout. Repaired, see its section.
- Shift with the number pad selected text. Repaired.
- A click on a window that had started behind the others is told to nobody, and the first keys got the rules of the program before. Repaired; 25 proves it.
- When the pipe name was taken and busy, the message did not say so. Repaired.
- CapsLock held at the lock makes the password fail. **A limit.**

**Assumptions that are answered**: Windows does report a window of an administrator that comes to the front by itself. A Win+L that keyrx sends again for the real keys locks; Win made by a rule does not.
At the lock screen a program still sees "its" desktop (`desktop=true`) with a window of low trust in front, so the lock must be asked for by itself; after a disconnect there is no desktop.
This Windows did not take a slow hook away; when the hook is removed on purpose, it is back after 4 s of use, and status says so.

**Starts.** 30 starts with the first press at a random time from 0 to 5 s: none lost, and status never said "remapping" too early. It says so after 0.4 to 0.6 s (in an earlier run up to 2.6 s); a key before that arrives plain.

**Order at a pause.** Keys that come while the last ones are still being sent wait behind them (`Os::is_given_back`); before, they overtook them. What was typed just before the
lock screen is handed out first.

**`let_go`.** With the loop slowed on purpose, 30 keys typed over a pause: the version before the repair lost 4 to 8 in each round; now 0 in 10 rounds.

## Before a release

- [ ] `vm-tests/run.sh` green on Windows 11, with the Japanese layout
- [ ] what `vm-tests` skipped, and sleep, on a real PC
- [ ] the programs in `scripts/release/products` (wish below), then an installation and a removal in the VM
- [ ] `tools/build.sh people`: `check_exe.py` finds no new system call; no network library
- [ ] a signature, or a word about the blue SmartScreen window
- [ ] a day of typing beside an IME

## Names of the shipped programs: a wish to the release helper

People get `keyrx.exe` and `keyrx-background.exe`. The first is built as `keyrx-windows`, because `keyrx-os-linux` already has a program `keyrx`, and two of
one name in one workspace overwrite each other. So the list `scripts/release/products` needs one more column, the name it is shipped with:

```
# package         program           shipped as        systems  bundle
keyrx-os-windows  keyrx-windows     keyrx             windows  service
keyrx-os-windows  keyrx-background  keyrx-background  windows  service
```

Both have to be in one folder. `next/os-windows/tools/build.sh people` renames in this way already, and holds the linker options that a release needs.

## What the app shows of it

Both facts that only Windows tells are on the screen (`next/app/src/ui/Top.tsx`, `Notices.tsx`; the list of all such texts is in `26-app.md`):

- **`mode: "standing_by"`**: "待機中: NAME がキーを変えています" / "Standing by: NAME changes keys", with a button that sends `resume` ("それでも keyrx を使う").
  It does not say that every key is as printed: NAME changes them. The names are those of `other_remappers`.
- **`stuck_keys`** (names such as `LCtrl`): "キーボードの本物の 左Ctrl を一度押して離してください。Windows の中で押されたままです。" / "Press and release the real left Ctrl once: Windows still holds it."

**Wish**: a sentence beside a rule that makes CapsLock a key to hold, only on Windows. "画面をロックするときは、先に CapsLock を離してください。押したままだと CapsLock がオンになり、パスワードが通らないことがあります。そのときは
Shift+CapsLock を一度押します。" / "Let go of CapsLock before the screen locks. If it is held, it can switch CapsLock on, and the password is refused. Then press CapsLock once
(Shift+CapsLock on a Japanese keyboard)."

## Keyboard numbers

Supported source: `kbdaddid`; our driver only in the test Windows (`17-decisions.md`, table in `24-windows-keyboards.md`). Nothing of kbdaddid was downloaded,
built or run: **all of this is tried with pretend drivers only.**

- `windows/drivers.rs` asks (read only): the list of kbdaddid, the interfaces of our driver, the keyboards that Windows knows. `drivers.rs` makes
  one list of it, `roster.rs` gives each keyboard a number for the host, `gate.rs` stops only keys of keyboards that have rules.
- Asked on a thread of its own at the start (1 s at most, then keyrx works without), 0.3 s after keyboards come or go, and every 5 to 60 s while one has no number yet.
- **From number to keyboard**: the list of kbdaddid names only the model. Its number is a hash of the instance path (16-bit FNV-1a), so keyrx finds the one
  plugged-in keyboard that has this model and this number. In mode 1 of that driver only the model is known.
- **What a pattern can match**: product name, hardware ids, instance path. `keyrx devices` shows the product name; two of one name get their number behind it.
- **Not sure**: two keyboards with one number. Both are named in `devices` and status, rules for either alone are off, rules for all apply.
- Status says: the driver marks nothing (no licence, or a restart is missing), it does not answer, its list is not understood, one keyboard has no number yet, or
  a key map of the driver itself is on.
- Keys without a mark or with an unknown one belong to "All other keyboards", for which only `"*"` applies.

## Progress

**The fourth outside review**, of these repairs, found two more, both repaired: a key that repeats in the moment of a pause stayed down, and after a pause the gate still believed what
it had seen before the hook was off. In the random tests the hand now also moves while keyrx sends, and one set of rules changes Shift itself.

**A hook of another program that is set after keyrx and is slow** (`vm-tests/30-skipped.sh`, *real*). Measured with a hook that stops every key: up to 250 ms Windows
obeys; after about 300 ms the programs get the key although the hook stops it later, and some releases (3 of 3 at 900 ms) are never told. Before the repair keys came twice
and Ctrl from a rule could stay down (3 of 3 rounds); now a press that comes too late passes (0 of 3).

**Raw Input tells what went past** (`gate/past.rs`, `windows/past.rs`; the owner allowed it on 2026-12-27). Windows gives it exactly the keys that no hook stopped, with the
same time, but only after the hook was done, so it decides nothing and corrects afterwards:

- a release that nobody told the hook ends what the rule holds, and the next stroke of that key has its rule again;
- a press with the time of one that the hook "stopped" went to the programs all the same, so its release is for them, too. This also covers a `LowLevelHooksTimeout`
  that somebody made shorter than the 250 ms of `is_late`: that number is now only the quicker way to know.
- the hook and Raw Input often both tell of a release. It counts once, and for its own keyboard: a tap on one keyboard ends no key that is held on another. Only a release without a known press, on a keyboard without a mark,
  ends any press of that key: better too early than never.
- It listens only while the hook is set. Of each key of each keyboard it keeps the last times, in memory, and nothing else; a release counts for an hour at most.
- Windows does not call a hook for a window of a process that asked for Raw Input. keyrx has no window; `vm-tests/31-own-window.sh` starts it in a terminal and types there.

The layout is asked for the release of `CapsLock` where it is Japanese or not known: the others tell every release. A window that does not say its layout makes it unknown, and
a `CapsLock` that arrives without a release shows that it is Japanese, whatever was read before. And not when Windows does not wait, for
what asks would reach the programs.

Limits: Raw Input does not tell of the Shift that Windows makes up around the number pad. If such a Shift goes past while Windows waits for less than 250 ms and the real Shift
belongs to keyrx because of a pause, Shift stays down until it is pressed once more.
Two keyboards with the same key held: one without a mark cannot be told from the others, so a tap on it ends the key. With marks this happens only if the hook hears of a whole
stroke after Raw Input told the next one. Several strokes of one key within one tick of the clock (10 to 16 ms) can be counted wrongly until its next stroke.

**A keyboard pulled out while a key is held** (`vm-tests/29-unplug.sh`, *real*): Windows keeps the key down until it is pressed once more, with keyrx and without it.

**The trial for a real PC**: `tools/trial/`, put together by `tools/trial/pack.sh`; `vm-tests/28-trial.sh` uses it as its user does.

**The third outside review** (`next/os-windows/review3/README.md`): findings 1 to 6 are repaired or written down here. `tests/random_desk.rs` is the test that was missing.

2026-12-26: all of `vm-tests` ran on real Windows, see "Results on real Windows"; rules for one program. Before: stages 1 to 5, the Wine trials, keyboard numbers, the
repairs after two outside reviews. Open: the two programs in the release list, a real PC, the text about CapsLock in the app.

Measured in Wine 10 on a busy Linux PC, not on Windows (`tools/wine/run.sh`, 74 checks):

| | |
|---|---|
| hook, longest of 100 calls | 0.21 ms |
| worker killed: its key released / rules back | 0.18 s / 1.08 s |
| worker stopped, loop hangs, hook hangs, hook thread hangs: ended after | 1.81 s, 1.45 s, 1.07 s, 1.09 s |
| watchdog killed / stopped: the worker ends after | 0.06 s / 3.3 s |

Learned: a mutant tested in a copy of the tree must not share `CARGO_TARGET_DIR` with the tree; cargo takes the changed library for the real one.
