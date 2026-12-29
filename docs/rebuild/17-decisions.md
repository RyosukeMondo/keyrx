# Decisions of the owner, and what follows

Where another document here says something else, this one is right until it is updated.

## 1. Two forms of configuration, one engine (2026-12-25)

TOML for everybody, Rhai scripts for experts; both are supported for good.

```
 profile.toml --> keyrx-config --\
                                  >-- keyrx-profile --> Keymap --> engine
 profile.rhai --> keyrx-script --/     (by file ending)  (the IR)
```

- The IR is `keyrx_engine::Keymap`. The engine, host, recorder and screens never learn which form it came from,
  except to show it.
- `keyrx-profile` is the only crate others load through:
  `load(path or text + form) -> Result<Loaded, Vec<Problem>>`, `Loaded { keymap, form, notes, places }`;
  a `Place` is file and line (a script may import another file). A `Problem` has a place, too.
- Every profile that the old compiler accepts must give the same `Keymap` as before (`convert(old) == new`), held by tests.
- `.krx` is not a form of configuration any more. `keyrx-migrate` still reads it.
- A script has limits: steps, time, memory, depth, sizes; no file, network or clock except importing files beside
  it. The same script always gives the same keymap.

### The app and a script

- The app shows the result of a script on the same keyboard picture, and *why* leads to the line of the script.
- **It never writes to a script.** Editing is off, with one sentence saying so and two ways on: open the
  script at that line in the user's editor (the app reloads when it is saved), or **"make an editable copy"**, which
  writes a new TOML profile beside it. The copy says that loops and variables are written out and that the
  two files no longer follow each other. The script stays the active one until the user chooses.
- Rejected: changes from the app as a second layer over the script. Two files would then decide one key, *why*
  would have two answers, and an edit of the script could silently undo or revive a change in the layer. Script
  users have the script for this freedom.

## 2. Screen: mockup A with the sentences of B

The keyboard picture is where one starts; the chosen key and the list of rules read as sentences.

## 3. Windows must know the keyboards apart

"No driver, so no rules per keyboard" is withdrawn. Compared in `24-windows-keyboards.md`. Decided 2026-12-25:

- Measure on the Dell first whether a driver is needed (the probe). **Done 2026-12-25: it is.** Raw Input came during the wait of
  the hook for 0 of 52 strokes (document 24, second run).
- So: a small driver that only marks each key with its keyboard. (First our own; changed the same day, see below.)
- A keyboard without its mark: only the rules for that keyboard are off, everything else works, and status, CLI and app
  name the keyboard and offer the repair. Never a guess which keyboard it was. (Where documents 13 and 24 say that the
  whole profile is refused, this is right.)
- The process that holds the hook and Raw Input never owns a visible window (finding of the first measurement, document 24).


Decided 2026-12-25, after the measurement:

- **A version without the driver, good for every day, comes first.** Until the driver has a real signature, rules for one keyboard
  do not work on an ordinary PC, and keyrx says so.
- **Where the number of a keyboard comes from: `kbdaddid`**, a driver that already exists (Applet LLC, MIT source, signed builds for
  money; document 24). Another company makes it, so our driver cannot be signed in its name. keyrx supports its numbers officially.
- **Our own driver does not grow.** It stays the smallest thing that shows, inside the test Windows and with a test signature, that a
  number reaches keyrx. No signature is applied for, and it is not released.
- **Buying a signed build** (30 USD, for one PC) is asked of the owner once keyrx is ready and works in the test Windows, together with
  what it brings. Until then nothing of kbdaddid is bought, downloaded or run.
- MIT code taken from others keeps its copyright notice, and a note says who read it and when. None has been taken so far.
- **Test Windows:** a virtual machine made with Vagrant on another computer of the owner (8 GB, 4 CPUs at most, off when unused,
  ports on localhost only). Test signing is switched on only there, never on a PC in use.
- Licence of `next/windows-driver`: MIT as well as AGPL, after a check that nobody else's code is in it.
- Before the driver goes into the VM, somebody who did not write it reviews the code.

- **Windows 11 evaluation edition: use it** (2026-12-25). The owner read sections 14.d, 2.b and 2.c(v) of its licence and decided that
  this use is fine. Conditions: only for tests of keyrx, shown to nobody; the last day of the 90 is written down and never extended,
  and then the machine and the ISO are deleted; a local user only, no Microsoft account; any other agreement that appears on the
  screen goes to the owner first; optional diagnostic data is not sent; at least 4 GB of memory stay free on the host.
- Order of the tests there: snapshot right after the installation, the version without a driver, then the test-signed driver.

## Decided on 2026-12-27

- **keyrx may read Raw Input on Windows**, to know which keys went past its hook (`29-windows-host.md`). Kept as small as the reason: only while the hook is
  set, only in memory, only the last times of a key; nothing is written or sent.
- **Linux, Windows and macOS all go on, on `main`, with commits and pushes as the work goes.** Before this the rebuild was only local. Still the owner's alone:
  version tags and releases, real keyboards, and the keyrx that runs on the owner's PC.

## Proposed, not decided by the owner: yamy (2026-12-25)

Reasons and numbers: `28-yamy.md`. Nothing here is built, and nothing was tried on Windows.

- **One remapper at a time.** While yamy (or another known remapper) runs, keyrx has no hook, stands by and says so by name in status,
  CLI and app. Both together only by a clear word of the user. keyrx never ends, pauses or changes the other program.
- **Injected keys** of other programs pass untouched.
- **`keyrx-migrate yamy FILE`** writes TOML, with a report entry for every statement: taken over, taken over differently, not
  possible, switched off. The original is only read.
- **Order in the engine:** rules for held modifiers, combinations in a sequence, prefix layers; then window actions and mouse.
- **Starting programs:** a profile holds only a name; what it starts stands in a file of the computer and is confirmed there.

Three questions for the owner are at the end of `28-yamy.md`.

## Decided on 2026-12-29: yamy

- **No reading of yamy files.** The owner wants a settings file of keyrx that behaves the same, made by hand and compared (`28-yamy.md`). `keyrx-migrate yamy` is not built.
- **keyrx may end yamy after a yes** of the user, and starts it again from the menu. Its files are never changed.
- **keyrx may run with the rights of an administrator** if the user asks for it, from a folder that ordinary programs cannot write to (`29-windows-host.md`). Before this it never did.
