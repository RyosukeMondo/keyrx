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
| 3b | watchdog: no byte for 2 s, the worker is ended | anything in the worker hangs, the hook thread too: the loop gives no sign of life when the hook thread does not answer |
| 3c | the worker ends when the watchdog ends or stops | the watchdog is killed |
| 4 | Windows removes the hook with its process; **the watchdog releases the keys the worker held** (Windows does not) | the worker crashes or is killed |
| 5 | after 3 crashes in a row no keyboard is used | it crashes at every start |
| 6 | everything is released at stop, pause and change | always. In the host |
| 7 | a silent loss of the hook is noticed and it is set again | Windows removed it (a hook that answers too late is removed and nobody is told) |

## Not possible without a driver

- Rules for one keyboard.
- Any rule in an administrator window, on the lock screen, at sign-in and in the UAC question: the hook is not called there. Keys type as
  they are printed.
- Win+L and Ctrl+Alt+Del cannot be changed: Windows takes them before the hook.
- Programs that refuse injected keys (some games) see no key at all while keyrx is on: pause it there.
- **Some keys on a Japanese layout** (半角/全角, 英数, ひらがな): a hook gets the press but not the release (reported, `28-yamy.md`). They work as a
  tap, not as a key to hold. *(VM)*

## Progress

2026-12-25: this note.
