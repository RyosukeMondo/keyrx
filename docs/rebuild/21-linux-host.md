# The Linux service

Crates `next/host` (all that is not about one operating system) and
`next/os-linux` (evdev, uinput, the program `keyrx`). Files for systemd and
udev: `next/os-linux/system/`. Nothing is installed and no real keyboard was ever
used: all tests make pretend keyboards.

## How it is built

```
 keyrx run (watchdog)
   |  starts, and reads a sign of life from a pipe
   v
 keyrx worker
   +-- key loop ---- Os trait --- evdev (taken keyboards) in, uinput out
   |     ^   \------ engine, recorder, emergency keys, trial
   |     | orders (a queue that wakes the loop)
   +-- socket threads --- Loader trait --- profile files
         ^
 keyrx status / profiles / pause ...   and the app
```

- **The arrow goes to the host.** `keyrx-host` has the trait `Os`; a system
  implements it and builds the program with `cli::main(&System { .. })`. The
  tests use a fake, `fake::Computer`, whose clock only moves when told to.
- **The loop** waits until a key comes, an order comes, or
  `Engine::next_deadline` is due. No polling. Times are those of the kernel
  (`CLOCK_MONOTONIC`), so a late loop still decides by when keys were typed.
- **A profile is read on another thread**, with a time limit (5 s), behind the
  trait `Loader`. The host does not know the forms: `ProfileFiles` asks
  `keyrx-profile`. A profile file is never written.
- **A profile is read in a process of its own** (`keyrx read-profile`, hidden),
  because a script can take all memory or never end. It has the lowest priority,
  1 GB of addresses, ends with the service, and ends itself after the limit.
- **What was kept is a copy** (`state/kept.json`). A start uses the file only if
  it still means the same; else the copy, with a note in `status`.
- **A keyboard is taken only when no key is down and nothing was typed for
  2 ms**; a key pressed in the moment of taking gives it back. Not taken:
  what no rule is for, what is not a keyboard, and outputs of keyrx.

## The six layers and what happens without them

Each has a test that sees it from outside (`tests/safety.rs`). To know that the
tests notice, each layer was switched off once (2026-12-25):

| Layer | Switched off by | Test that failed |
|---|---|---|
| 1 emergency keys | the chord never counts | `layer_1_both_ctrl_and_escape` |
| 1 | holding Esc never counts | `layer_1_escape_alone_for_three_seconds` |
| 2 trial | the time never ends | `layer_2_a_new_profile_goes_unless_it_is_kept` |
| 2 | a closed connection is ignored | `layer_2_..._whoever_tried_it_is_killed` |
| 3 watchdog | silence has no limit | `layer_3_a_stopped_service_is_ended`, `..._a_loop_that_hangs_...` |
| 3 | the sign of life comes from another thread | `layer_3_a_loop_that_hangs_...` |
| 3 | the worker does not end with its watchdog | `layer_3_without_a_watchdog_the_service_ends` |
| 4 the kernel cleans up | a child process keeps the keyboard open | `layer_4_kill_9_...` |
| 5 crashes in a row | there are never too many | `layer_5_after_three_crashes_...` |
| 5 | a good run is not noticed | `layer_5_a_good_run_in_between_...` |
| 6 release | nothing is released | `layer_6_stop_pause_and_change_...` |

Also: no check of the user (`another_user_gets_no_answer` fails); time never
passes for the engine (`same_as_before` fails); no look after the grab
(`whoever_else_reads_it_...` fails). Without the 2 ms of quiet before the grab
that last test fails only in 1 of 5 runs: the moment is hard to hit.
A script read in the service itself, and a reader without an end:
`a_hostile_script_does_not_disturb_typing` fails.

These changes found two weak tests, which were made stronger, and the stronger
one found a real mistake: taking a keyboard in the moment a key goes up left
that key down for every other program. Now it is taken only after 2 ms without
a key (0 of 1,871 times wrong; before, 4 of 1,455).

## Measured

Ryzen 9 6900HX (16 threads), kernel 7.0, 2026-12-25, `SHOW=1
scripts/uinput-tests.sh`. The computer was **not idle**: other builds ran.

| From | To | Time |
|---|---|---|
| both Ctrl and Esc | plain keyboard | 0.3 to 0.7 ms |
| `kill -9` of the worker | plain keyboard | 0.8 to 3.3 ms |
| `kill -9` of the worker | rules work again | 0.9 s (0.5 s of it on purpose) |
| `kill -9` of the watchdog | plain keyboard | 0.6 to 1.6 ms; worker frozen too: 0.8 to 1.4 ms |
| `SIGSTOP` of the worker | plain keyboard | 1.98 s (limit 2 s) |
| a loop that hangs | plain keyboard | 0.54 to 0.58 s (limit set to 0.6 s) |
| the program that tried a profile is killed | old profile | 4 to 5 ms |

**Added delay** (`tests/latency.rs`, release build, 10,000 events each, keys that
send one key at once): from just before the write to the pretend keyboard until
a program has read the key. In turn, through the service and on a second
pretend keyboard without it. The computer had a load of 20 to 30 on 16 threads,
so an idle computer is **not measured**.

| us | p50 | p99 | p99.9 | max |
|---|---|---|---|---|
| without keyrx | 27.9 | 686.8 | 2397.6 | 5704.8 |
| with keyrx | 73.1 | 1180.8 | 3045.1 | 6581.5 |
| difference | 45.2 | 493.9 | 647.5 | 876.7 |
| difference, recording | 49.9 | 620.3 | 205.9 | 1653.3 |

An earlier run, just as busy: p50 52.0, p99 978.5; recording 46.5 and 941.5.
The goal, p99 below 1 ms, was met each time, but only just in that run.

**Hostile scripts** (`tests/scripts.rs`): four scripts (an endless loop, endless
sorting, two that take memory) were tried while somebody typed on another
profile, with a limit of 1.5 s. Each was refused after 1.0 to 1.5 s; no key was
lost, half of them came within 0.09 ms and the worst after 5.1 ms; the service
itself needed 44 kB more.

**The same keys as before** (`tests/same_as_before.rs`): 400 key events of
made-up typing, twice, for each of the nine examples (example 5 on three
keyboards) went through a pretend keyboard and the service. The old engine got
the same events with the times at which they were really written. The keys and
their order were the same; half of them came less than 0.07 ms after the moment
the old engine gives, the worst 5.5 ms. The service read the example scripts as
they are. The typing keeps 8 ms away from time limits and
avoids the known defects of the old engine. Six blocks of the owner's profiles:
the same; one file is not read by the old compiler either.

## The socket, for the app

`$XDG_RUNTIME_DIR/keyrx-next/control.sock`, or `KEYRX_SOCKET`; mode 0600, and
the service asks the kernel for the user of every connection. One JSON object
per line. `next/host/src/protocol.rs` is the only definition; use its types.

```
-> {"v":1,"id":7,"ask":"use","profile":"work"}
<- {"v":1,"id":7,"ok":{"is":"trial","profile":"work","seconds":15.0,"notes":[]}}
<- {"v":1,"id":7,"ok":{"is":"trial_ended","profile":"work","kept":true,"because":"kept"}}
-> {"v":1,"id":8,"ask":"check","profile":"bad"}
<- {"v":1,"id":8,"error":{"kind":"bad_profile","message":"...","problems":[...]}}
```

| ask | with | ok is |
|---|---|---|
| `status` | | `status`: mode, profile, trial_seconds_left, recording, notes ... |
| `devices`, `profiles` | | `devices`; `profiles` with the `form` of each |
| `check` | profile | `checked` |
| `use` | profile | `trial` now, `trial_ended` later |
| `keep`, `back`, `pause`, `resume`, `lock`, `stop` | | `done` |
| `record` | on | `done` |
| `why` | all_keys, japanese | `why`: cards, and the place (file, line) of each rule |
| `save` | all_keys, confirmed | `saved`, or `confirm`: ask the user first |
| `input_method` | on, language | `done` |

- **Keep the connection of `use` open.** When it closes, the profile before
  comes back at once. `keep` may come from any connection.
- The service does not tell about changes by itself: ask `status` again.
- `status.recording` has to be visible on the screen.

## Privacy

- The recorder is off after every start. It forgets when it is switched off, on
  `lock`, on `pause`, at the emergency keys and at the key Pause.
- What it keeps is in memory only: no swap (if the unit allows it), no memory
  image, no other program of the user can look into the process.
- Tests: no file, no answer and no message contains what was typed until
  somebody saves it; while typing, the process writes the same number of bytes
  with and without recording.

## How to run it

```
scripts/uinput-tests.sh                      # all; root only inside a container
SHOW=1 scripts/uinput-tests.sh safety        # one file, with its numbers
SHOW=1 scripts/uinput-tests.sh --release latency
cargo test -p keyrx-host                     # needs nothing
```

By hand: `keyrx devices`, then `keyrx run --device "NAME"`. Without a name it
refuses. Rights and the unit: `next/os-linux/system/README.md`.

`keyrx@.service`: `systemd-analyze verify` finds nothing, `systemd-analyze
security --offline=yes` says 1.1 (OK). `udevadm verify` only says that the group
`keyrx` does not exist here. **The unit has never run**: that needs root on a
real system. The watchdogs are a chain: key loop, then the watchdog of keyrx
(2 s), then systemd (30 s, longer than the slowest start), which only matters if
the watchdog of keyrx freezes.

## Not done, and known limits

- **Screen lock over D-Bus** (logind). The message `lock` is there; somebody has
  to send it.
- **LEDs**: nothing is done with them, like in the old daemon. CapsLock on a
  taken keyboard does not light up.
- **Input method**: only by the message `input_method`.
- **The app gets no news by itself**, see above.
- **Not moved from the old daemon**: a minimum time of 5 ms between press and
  release for some games. On a text console keys do not repeat, as before.
- Absolute axes of a keyboard (a touchpad in the same device) are not passed on,
  so such devices are not listed.
- A watchdog stopped with `SIGSTOP` is noticed by systemd only. A process that
  hangs inside the kernel cannot be killed by anybody.
- When the output is removed, a program that reads slowly may miss the last
  releases; the kernel drops them. Desktops release the keys of a removed
  keyboard themselves.
- Rules that share a layer between two keyboards were only tested with the fake.
- Real keyboards, suspend, and days of use: **not checked**.
- Windows and macOS: `keyrx-host` compiles for both (`cargo check --target
  x86_64-pc-windows-msvc`, `aarch64-apple-darwin`); its watchdog and socket are
  for Unix only, and nothing was run there.

## Progress

2026-12-25: stage 1 of the host is complete but for the list above, with
`keyrx-profile` for both forms. Next: news on the socket, logind, and a first try
on a spare keyboard by the owner.
