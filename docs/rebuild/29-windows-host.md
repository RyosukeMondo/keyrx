# keyrx on Windows without a driver

Crate `next/os-windows`: the same host, engine, profiles, trials, recorder, CLI and protocol as on Linux
(`21-linux-host.md`). Only what follows differs. Facts marked *(probe)* were measured, see `24-windows-keyboards.md`;
*(VM)* waits for a test on real Windows.

## Processes and threads

```
 keyrx run            watchdog: no hook, no window
   |  life: a byte in every round, on a pipe      ^ memory both can see:
   |  start, stop, kill                           | which keys keyrx holds down
   v                                              v
 keyrx worker         no visible window, ever
   +- hook thread     only the hook: queue the key, answer. Highest priority
   +- loop            Os trait: queue -> engine -> SendInput
   +- eyes            hidden window: lock, user switch, sleep, sign-out, desktop, window in front
   +- parent          waits for the end of the watchdog
   +- pipe threads    \\.\pipe\keyrx-next-SESSION-USER  <- CLI, app
        +- keyrx read-profile   (a script, in a process of its own with 1 GB at most)
```

- **While keyrx is on, the hook stops every key that is not injected**, and the loop sends all of them again, changed or not.
  So keys stay in order when the engine has to wait (tap or hold). Injected keys, ours included, pass untouched.
- **One keyboard for the host**, "All keyboards", with no name a pattern could fit. So `"*"` works and a rule for one keyboard is off.
  Status names its lines and the reason. Which keyboard a key is from is asked in one place, the trait `Marks`, from
  `dwExtraInfo`; without the driver it always answers "not known". Nothing guesses.
- **Repeat** comes from the keyboard: when it repeats a key, keyrx presses the key again that it pressed last and still holds, as
  the Linux kernel does for its output.
- **A key pressed before keyrx took over** keeps its release: the hook only stops the release of a press it stopped.
- **Out of sight** (lock, Win+L, Ctrl+Alt+Del, UAC, user switch, sleep, an administrator window in front): releases can be missed there. The
  loop then acts as if the keyboard were unplugged and plugged in again: everything held is released, layers held by a key end.

## Layers of safety

| | Layer | When |
|---|---|---|
| 1 | emergency keys, pause | the rules are bad. In the host, as on Linux |
| 2 | trial, "keep it?" | a new profile locks the user out. In the host |
| 3a | the hook lets every key pass when the loop has not fetched one for 1 s | the loop hangs |
| 3b | watchdog: no byte for 1.5 s, the worker is ended | anything in the worker hangs, the hook thread too: when the hook thread does not answer for 0.75 s, the loop ends the worker |
| 3c | the worker ends when the watchdog ends or stops | the watchdog is killed |
| 4 | Windows removes the hook with its process; **the watchdog releases the keys the worker held** (Windows does not) | the worker crashes or is killed |
| 5 | after 3 crashes in a row no keyboard is used | it crashes at every start |
| 6 | everything is released at stop, pause and change | always. In the host |
| 7 | a silent loss of the hook is noticed and it is set again | Windows removed it (a hook that answers too late is removed and nobody is told) |

## The pipe, and why it is safe

`\\.\pipe\keyrx-next-SESSION-USER` speaks the protocol of `21-linux-host.md`. Every line below holds alone:

- **Rights**: only this one sign-in of this user (its logon SID) may open it: no other user, no service, no other sign-in of the
  same user. Programs of lower trust (a browser tab, a sandbox) may not even read it.
- **No network**: `PIPE_REJECT_REMOTE_CLIENTS`.
- **Nobody can take the name before**: the service does not start if the name is taken (`FILE_FLAG_FIRST_PIPE_INSTANCE`); a client
  asks who made the pipe before it says a word, and lets the service only look at who it is, not act as it.
- The service asks for the session of every client once more. What a program of the user can do through the pipe it could do without keyrx, too.

## Beside another remapper, and at sign-in

- yamy, nyamy, AutoHotkey, PowerToys Keyboard Manager and others (`remappers.rs`, by name of the program): while one runs, the mode is
  `standing_by`, no key is touched, and `keyrx status` says the name. `keyrx resume` means "use it anyway", for that one, until keyrx ends;
  `run --beside NAME` says it at the start. No other program is ever ended.
- `keyrx autostart on` writes one value into the registry of the user (`HKCU\...\Run`); no administrator. It starts
  `keyrx-background.exe`, the same program without a window for its text. The Task Manager shows it and can switch it off. The uninstaller removes it.
- For the status there is the app. A sign in the tray is not built.

## Not possible without a driver

- Rules for one keyboard.
- Any rule in an administrator window, on the lock screen, at sign-in and in the UAC question: the hook is not called there. Keys type as
  they are printed.
- Win+L and Ctrl+Alt+Del cannot be changed: Windows takes them before the hook.
- Programs that refuse injected keys (some games) see no key at all while keyrx is on: pause it there.
- **Some keys on a Japanese layout** (半角/全角, 英数, ひらがな): a hook gets the press but not the release (reported, `28-yamy.md`). They work as a
  tap, not as a key to hold. *(VM)*

## Tests

| Where | What | How |
|---|---|---|
| Linux | all that decides: gate, keys (against the Linux table), output, checks, the whole service on a pretend Windows | `cargo test -p keyrx-os-windows` |
| Wine | the real program: hook, SendInput, pipe, two processes, killed and frozen ones, other remappers, sign-in value | `next/os-windows/tools/wine/run.sh` |
| Windows VM | what Wine cannot show: lock, UAC, administrator windows, Japanese keys, AltGr, times, rights of the pipe | `next/os-windows/vm-tests/run.sh` **not run yet** |

Wine cannot show: a hook that Windows removes; windows of an administrator; lock screen, sleep, user switch; rights and first instance of
a pipe; which releases a Japanese layout swallows; real times.

## Before a release

- [ ] `vm-tests/run.sh` green on Windows 11, with the Japanese layout
- [ ] sleep and a second user on a real PC (the VM has neither)
- [ ] the programs in `scripts/release/products`, called `keyrx.exe` and `keyrx-background.exe`, then an installation and a removal in the VM
- [ ] `tools/build.sh people`: `check_exe.py` finds no new system call; no network library
- [ ] a signature, or a word about the blue SmartScreen window
- [ ] a day of typing beside an IME

## Keyboard numbers (next stage)

Supported source: `kbdaddid`; our driver only in the test Windows (`17-decisions.md`, table in `24-windows-keyboards.md`).

- Done, pure: `marks.rs` reads both marks with the list of keyboards and says this keyboard, no mark or not sure; `marks/theirs.rs` reads the
  list of kbdaddid strictly and counts its number for an instance path. Held to `next/windows-driver/test/mark-vectors.list` and to
  `src/marks/theirs-vectors.list`. Nothing of kbdaddid was downloaded, built or run.
- To do: ask both drivers for their lists (read only, again when keyboards come and go); a gate that takes single keyboards; their names in
  `keyrx devices`; status when the driver is there but marks nothing, when two share a number, and when one of its own key maps is on.
- What a profile can match: the hardware id names a model, so both of two equal keyboards. The number for an instance path (16-bit FNV-1a) leads to
  exactly one plugged-in keyboard, whose product name Windows knows. That is worth it: it gives readable names, and equal keyboards apart.
  In mode 1 of the driver, or when two paths give one number, only the model remains.

## Progress

2026-12-25: stages 1 to 5 and the Wine trials. Not run on real Windows. Open: the VM tests, the two programs in `scripts/release/products`
(their names there have to become `keyrx.exe`), a sign in the tray, keyboard numbers.

Measured in Wine 10 on a busy Linux PC, not on Windows (`tools/wine/run.sh`, 60 checks):

| | |
|---|---|
| hook, longest of 100 calls | 0.21 ms |
| worker killed: its key released / rules back | 0.16 s / 1.05 s |
| worker stopped, loop hangs, hook hangs, hook thread hangs: ended after | 1.67 s, 1.46 s, 1.06 s, 1.08 s |
| watchdog killed / stopped: the worker ends after | 0.07 s / 7.8 s |

Learned: a mutant tested in a copy of the tree must not share `CARGO_TARGET_DIR` with the tree; cargo takes the changed library for the real one.
