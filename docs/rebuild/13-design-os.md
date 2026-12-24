# Keyboard input and output on three systems

Facts and sources: `research-os-and-shell.md`. "Unconfirmed" there stays
unconfirmed here. Nothing below was tried on real Windows or macOS yet.

## Recommended backends

| | Take keys | Send keys | Rights | Cannot do (must be said in the app) |
|---|---|---|---|---|
| Linux | evdev + `EVIOCGRAB` | uinput | system service, or `uaccess` rule | nothing while the service hangs, hence the watchdog |
| Windows | low-level hook | `SendInput` with scan codes | normal user; elevated or signed `uiAccess` for administrator windows | rules per keyboard; lock screen and UAC; Win+L, Ctrl+Alt+Del; some games |
| macOS | IOHID seize | Karabiner virtual keyboard (public domain) | root helper, Input Monitoring, driver approval | password fields unless seized: test on hardware |

### Windows: options

- **A. Hook (recommended).** No driver, no signing needed to try it. Windows
  removes a hook that answers later than at most 1,000 ms and does not say so,
  so the hook thread does nothing but hand over, and a tagged probe key checks
  that it is alive.
- **B. Own driver.** Would give rules per keyboard and work earlier at sign-in.
  Rejected: needs an organisation, an EV certificate and WHCP.
- **C. Interception driver.** Rejected: its licence forbids commercial use, which AGPL
  cannot carry, and an anti-cheat vendor lists it as forbidden.

The current Windows code (3,925 lines) already combines a hook with Raw Input
to guess the keyboard. The guess is a heuristic; keep it out of the new promise
until it is measured on the Dell.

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
everywhere. A rule a system cannot follow (per keyboard on Windows) is a message
with a line number at load, never silently ignored.

## Always back to the normal keyboard

| Layer | Works when | Linux | Windows | macOS |
|---|---|---|---|---|
| 1. Emergency keys, read before any rule: both Ctrl + Esc, or Esc alone for 3 s | the configuration is bad | exists today | to build | to build |
| 2. Trial apply: "keep this?" for 15 s, else back | the new configuration locks you out | to build | to build | to build |
| 3. Watchdog process; no heartbeat, kill | the service hangs | to build | OS removes the hook | to build |
| 4. Process death releases the keyboard | it crashes | by the kernel | expected, unconfirmed | expected, unconfirmed |
| 5. Pass-through start after 3 crashes in a row | it crashes at every start | to build | to build | to build |
| 6. On stop or change, release what is held (`Engine::held`) | always | exists | exists | to build |

Each layer needs one test with the pretend keyboard on Linux; Windows and macOS
need the same list on hardware.

## Building Windows without the Dell

`cargo xwin build --release --target x86_64-pc-windows-msvc -p keyrx-lab` on
um690-01 gave a 1.0 MB program in 30 s. The Dell only ever receives the
finished file. For releases: GitHub Actions (free for public repositories),
paused today. The program was **not run** on Windows yet.
