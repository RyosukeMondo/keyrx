# Keyboard input and output on three systems

Facts and sources: `research-os-and-shell.md`. "Unconfirmed" there stays
unconfirmed here. Nothing below was tried on real Windows or macOS yet.

## Recommended backends

| | Take keys | Send keys | Rights | Cannot do (must be said in the app) |
|---|---|---|---|---|
| Linux | evdev + `EVIOCGRAB` | uinput | system service | nothing while the service hangs, hence the watchdog |
| Windows | low-level hook, plus a small driver that marks each key with its keyboard | `SendInput` with scan codes | normal user; administrator once for the driver; elevated or signed `uiAccess` for administrator windows | rules per keyboard without that driver; lock screen and UAC; Win+L, Ctrl+Alt+Del; some games |
| macOS | IOHID seize | Karabiner virtual keyboard (public domain) | root helper, Input Monitoring, driver approval | password fields unless seized: test on hardware |

### Linux: options

- **A. Small system service with grab + uinput (recommended).** Only it can read
  keyboards; the app talks to it over a local socket limited to the user.
- **B. `uaccess` rule, everything as the user.** Simplest to install. Rejected as
  the default: every program of the session could then read every key.
- **C. libei / portals.** No special rights. Rejected: capture starts only when
  the pointer crosses a screen edge, so it cannot remap.

### Windows: options

- **A. Hook, and a driver that only marks keys (recommended).** Sources and reasons:
  `24-windows-keyboards.md`. The hook alone needs no driver but cannot know the keyboard. The driver writes a number for
  the keyboard on each key and changes nothing; first an existing one (`kbdaddid`), later our own. Windows
  removes a hook that answers later than at most 1,000 ms and does not say so,
  so the hook thread does nothing but hand over, and a tagged probe key checks
  that it is alive.
- **B. Own driver with all the rules.** Would also work at sign-in. Rejected: a mistake in it takes away every
  keyboard, and signing costs the same as for the small one: an organisation, an EV certificate and, from the second half
  of 2027, WHCP tests.
- **C. Interception driver.** Rejected: its licence forbids commercial use, which in our
  reading AGPL cannot carry (no legal advice taken), an anti-cheat vendor lists it as forbidden, and after ten
  reconnects the keyboard is dead until a restart.

The current Windows code does not tell keyboards apart: Raw Input names them, but the keys come from the hook, which
does not. A rule for one keyboard never applies there and makes its key dead (from reading, `24` section d).

### macOS: options

- **A. Karabiner's virtual keyboard driver (recommended).** One more install step.
- **B. Event tap only.** No driver. Rejected as the main way: silent while any
  app uses secure input. Useful as a first, reduced version.
- **C. Own driver.** Rejected: Apple must grant the entitlement, and waits of
  months are reported.

There is **no** macOS backend in the repository today; "three systems" is new work.

## One configuration for all

Keys are named by position (`Ro`, `Henkan`), never by OS code; each `os-*`
crate has the one table for its system. `keyboard.match` takes the same glob
everywhere. A rule a system cannot follow (per keyboard on Windows without the marking driver) is a message
with a line number at load, never silently ignored.

## Always back to the normal keyboard

| Layer | Works when | Linux | Windows | macOS |
|---|---|---|---|---|
| 1. Emergency keys, read before any rule: both Ctrl + Esc, or Esc alone for 3 s | the configuration is bad | exists today | to build | to build |
| 2. Trial apply: "keep this?" for 15 s, else back | the new configuration locks you out | to build | to build | to build |
| 3. Watchdog; no heartbeat, let go | the service hangs | to build: a second process kills it | to build: the hook thread itself passes keys through when the engine thread stops answering, and matches the emergency keys itself. Windows removes a hook only if the hook thread hangs | to build |
| 4. Process death releases the keyboard | it crashes | by the kernel | expected, unconfirmed | expected, unconfirmed |
| 5. Pass-through start after 3 crashes in a row | it crashes at every start | to build | to build | to build |
| 6. On stop or change, release what is held (`Engine::held`) | always | exists | exists | to build |

Each layer needs one test with the pretend keyboard on Linux; Windows and macOS
need the same list on hardware.

## Building Windows without the Dell

`cargo xwin build --release --target x86_64-pc-windows-msvc -p keyrx-lab` on
um690-01 gave a 1.0 MB program in 30 s. The Dell only ever receives the
finished file. For releases: GitHub Actions (free for public repositories);
the main workflow is disabled today. The program was **not run** on Windows yet.
