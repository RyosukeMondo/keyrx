# The Linux service

Crates `next/host` (all that is not about one operating system) and
`next/os-linux` (evdev, uinput, the program `keyrx`). Files for systemd and
udev: `next/os-linux/system/`. No real keyboard of a person was ever
used: the tests make pretend keyboards, and the package was tried on two desktops in a
virtual machine ("On two real desktops").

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
  2 ms**; a key pressed in the moment of taking gives it back. A second open
  file, the witness, gets what all other programs get, so it is known who saw
  which key (`next/os-linux/src/handover.rs`). Keys that were typed before a
  keyboard is given back and not read yet are still typed by keyrx. Not taken:
  what no rule is for, what is not a keyboard, and outputs of keyrx.

- **The service is two processes that nothing in a terminal can stop.** Both
  ignore Ctrl+Z and the like; the worker has a session of its own; Ctrl+C,
  Ctrl+\ and closing the terminal end both in order. Both keep their memory from
  other programs and from the swap disk.
- **Bytes on the pipe** to the watchdog: `.` alive, `k` alive and a key was used,
  `H` the loop hangs and the worker ends itself, so nobody calls it a crash;
  then what blocks it: `P` pause, `E` emergency keys, `R` nothing, `C` crashes.
  So the next worker, or the next watchdog (`state/block`), begins as this one
  ended.
- **One keyrx for each keyboard name of the computer**: a lock on one byte of
  `/dev/uinput`, chosen by the name (`next/os-linux/src/claim.rs`), held as long as
  the process lives, also while the keyboard is given back or pulled out. The
  other one says "failed" and asks again only at `keyrx resume`. Not one for the
  whole computer: two people with two keyboards are fine, and so are tests side
  by side. Two keyboards with the same name go to the same keyrx.
- **The session** comes from logind over D-Bus (`next/os-linux/src/dbus.rs` and
  `dbus/wire.rs`, no dependency). Present: a session of this user is in front of `seat0`,
  not remote, class `user`, `LockedHint` false. Only messages of the bus itself and
  of the connection that owns logind's name are read, longer ones than 64 kB are
  thrown away, and no signal is kept, only that there was one.
- **The notice on the screen** for a recording goes to the notification service of
  the desktop (`next/os-linux/src/notice.rs`), from a thread of its own.
- **Files of its own are never written through a link** (`next/host/src/files.rs`).

## The six layers and what happens without them

Each has a test that sees it from outside (`tests/safety.rs`). To know that the
tests notice, each layer was switched off once (2026-12-25):

| Layer | Switched off by | Test that failed |
|---|---|---|
| 1 emergency keys | the chord never counts | `layer_1_both_ctrl_and_escape` |
| 1 | holding Esc never counts | `layer_1_escape_alone_for_five_seconds` |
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
(`no_key_is_lost_or_left_down_...` fails). Without the 2 ms of quiet before the grab
that last test fails only in 1 of 5 runs: the moment is hard to hit.
A script read in the service itself, and a reader without an end:
`a_hostile_script_does_not_disturb_typing` fails.

These changes found two weak tests, which were made stronger, and the stronger
one found a real mistake: taking a keyboard in the moment a key goes up left
that key down for every other program. Now it is taken only after 2 ms without
a key (0 of 1,871 times wrong; before, 4 of 1,455).

### Found by the outside review (2026-12-25)

| Finding | Now | Test |
|---|---|---|
| Ctrl+Z stops both processes, keyboard dead | ignored | `a_terminal_cannot_stop_it_...` |
| only the watchdog is stopped | the worker sees 40 unread bytes, after 5 limits, and ends | `a_stopped_watchdog_...` |
| crashes cannot be written down | counted in memory, and no keyboard is touched | `if_crashes_cannot_be_counted_...`, `crashes_that_cannot_be_written_...` |
| 32 idle connections crash it | 8 at most, the others are told; silent ones go after 10 s; no thread that panics | `many_connections_...` |
| emergency or pause forgotten in a crash | the watchdog knows | `a_crash_does_not_end_...` |
| any program can start to record | confirmed on the keyboard | `a_program_cannot_begin_...`, `next/host/tests/recording.rs` |
| the watchdog can be read by others | both prepare the same way | `no_other_program_looks_into_...` |
| two services on one keyboard | the lock above | `a_second_service_never_...` |
| nobody says that the screen is locked | logind | `next/os-linux/tests/session.rs` |
| Esc for 3 s in a game | 5 s, with a message and a note | `escape_works_with_a_stuck_key_...` |

### Found by the second outside review (2026-12-25)

| Finding | Now | Test |
|---|---|---|
| a flood of signals took 554 MB in 6 s, from any program | only the bus and logind's own connection are read; a mark instead of a queue | `what_other_programs_send_takes_no_memory_...` |
| an empty struct never ends the parser | refused, and every step has to go forward | `dbus/wire/tests.rs` |
| a recording outlives its program and everybody reads it | it belongs to one connection, for 10 minutes | `only_the_connection_that_records_...`, `it_ends_after_ten_minutes_...` |
| a program can give a false reason for the two keys | a notice of keyrx itself | `keyrx_says_itself_...`, `next/os-linux/tests/notice.rs` |
| after unplugging, the second service took the keyboard (4 of 8) | a lock by name | `a_keyboard_that_was_pulled_out_...` (20 rounds) |
| Space held 250 to 400 ms gave a tap during a question | the real press counts | `a_kept_key_counts_from_...` |
| questions can be repeated without end | a growing pause | `after_each_refusal_...` |
| Esc does nothing while a nameless key repeats | repeats do not count | `escape_works_while_a_nameless_key_repeats` |
| presence ignores the seat | `seat0` only | `it_follows_lock_...` |
| eight connections block `resume` | one more place for those orders | `with_too_many_programs_...` |
| a test of typing failed once in 10 runs | below | `taking_in_the_middle_of_...` |

**The lost key was real.** On the version that was reviewed that test failed 11
times in 100 (8 at once), and nearly each time one key of 1,200 was missing. There
were two causes, and a third mistake came in with the first repair:

1. Keys typed between the last read and the call that gives the keyboard back
   went to nobody. They are now read and typed.
2. The clock of an open file is set after opening. If a key was typed between the
   two, the kernel leaves the mark of a loss, but hides it until the next key
   comes. The mark says "throw the next events away", so the first key after the
   grab was lost. Marks as old as the open file do not count now (`node.rs`).
3. The library remembers "taken" and does not take a second time. After the new
   give-back every key was typed twice. The kernel is now called directly.

Reading the state of the keys also emptied the queue, which could lose a tap once
in 500 ms while another key is down; now the second open file is asked.

Now: that test passed 200 of 200 times with 8 at once, and 200 of 200 with 12 at once
beside 16 endless loops on 16 threads. A second test types up to 5 keys in a row
at random times while a keyboard is taken and given back about 330 times in 20 s:
24 of 24, about 12,000 presses each, none lost or doubled. A third one aims at the
two moments above (`a_key_typed_while_a_keyboard_is_opened_or_taken_...`): 400 rounds,
24 of 24, and 12 of 12 under load.

The mistakes were put back one by one: 19 of 19 in the host, the messages of
logind and the notice were seen, and 4 of 4 with pretend keyboards (lock by device
instead of name, last keys thrown away, hidden mark believed, no look after the grab).

### Found by the third outside review (2026-12-25)

Nothing blocking, and no key lost, doubled or stuck in the 6,860 taps of the review.

| Finding | Now | Test |
|---|---|---|
| killed within 20 ms after the emergency keys, the next process took the keyboard again (8 of 8), also after a trial | the watchdog is told before a keyboard is free (`service/way_out.rs`) | `the_watchdog_knows_before_...`, `it_is_remembered_if_the_process_ends_...` |
| emergency keys pressed while the loop hangs are forgotten | a last look, below | `it_counts_although_nobody_reads_the_keys` |
| `keyrx record`, started by any program, asks in the name of keyrx | up to three programs that started it are named, too | `a_program_cannot_ask_in_the_name_of_keyrx` |
| keys read together with the emergency keys were dropped | typed plain, without rules | `what_is_read_together_with_...`, `..._after_five_seconds_...` |
| pulling out a second keyboard with a key down ended the wait for Escape | only the keyboard with Escape matters | `pulling_out_another_keyboard_...` |
| a command talks to whoever has the socket | only to a service of the same user | `a_service_of_another_user_is_not_asked` |
| tests of D-Bus passed without their tools | they fail | |

**The last look** (`next/host/src/last_look.rs`, `next/os-linux/src/last_look.rs`).
A dead keyboard makes people press the way out, so it has to count. What was
typed during a hang waits in the kernel, in the queue of the open file that
holds the keyboard, and is gone with the process. So a thread of the worker
watches the sign of life. At seven eighths of the limit (1.75 of 2 s) it reads
that queue through a second number of the same open file, tells the watchdog if the
emergency keys are in it, and ends the process. It never reads while the loop
lives. Starting plain after *every* hang was the other way: simpler, but a
keyboard without its rules for a reason the user does not see. Its limits:

- The kernel keeps about 64 events (more for a keyboard with a wheel), some ten taps, or a second
  of a key that repeats. If there were more, nobody knows what was pressed, and the plain keyboard stays; `status` and
  the journal say this reason (`keys_lost`), not that the emergency keys were pressed.
- Keys of all keyboards are put in the order of their time, so a chord across the halves of a split
  keyboard counts. What was told last stays: a loop that wakes up just before the end cannot
  take it back.
- A process that is stopped or gets no time from the computer cannot look. Then
  the watchdog ends it after 2 s and keys pressed meanwhile are forgotten.
- What is pressed when the keyboard is plain already and the next process
  starts (about 1 s) is seen by nobody.
- Escape alone for 5 s cannot be told: the limit is 2 s. The keyboard is plain by
  then, and it is not taken again while a key is down.

**A stop could be taken for a crash.** Random typing (`fuzz`, limit set to 0.3 s) failed twice in about 100
rounds; the one that was looked at: `keyrx stop` was answered, and the service was still there 5 s later.
Giving the keyboards back can take longer than the watchdog waits, which then
started the next process. Now the loop says that it ends (`S` on the pipe), has
3 s for it, and nothing starts after that (`layer_6_a_stop_that_takes_long_is_no_crash`). The log of that round was not
kept, so that this was its cause is a conclusion; since then 120 of 120 rounds passed.

**Keys typed twice at the give-back** (found by the test above on a busy computer: 7 keys, one hand-over
of 400). The service types what no other program got, and a second open file, the witness,
stands for the others. The kernel keeps 64 events for a file. In `ungrab` this process
reads its own queue and then that of the witness; if it is stopped between the two until
the witness has more than 64, the kernel throws the older ones away, and everything the witness did not
show counted as "nobody got it". Now only one moment counts: the others get everything from the first event
of the witness on, whatever is missing later (`missed_before_return`). If that first one is
gone as well, the time just before the call decides.

The test holds the process up at that place on purpose, and types 14,000 events a second.
Keys typed twice, in hand-overs without another load (100 of each) and beside 32 endless loops (200 of each before, 800 now):

| Held up | before, idle | before, busy | now, idle | now, busy |
|---|---|---|---|---|
| 0 | 0 | 13 in 5 | 0 | 0 |
| 0.3 ms | 0 | 68 in 9 | 0 | 0 |
| 1 ms | 15,058 in 92 | 465 in 22 | 0 | 0 |
| 3 ms | 10,135 in 100 | 7,902 in 193 | 0 | 0 |

**What stays: a key can be lost, not doubled**, and only when the kernel had to throw
something away: more than 64 events, some ten taps, while the process does not run. Most of those were lost
before, too: they were in no queue any more. The rest is typed between the time that was noted and the
change. A lost key is seen and typed again; a second Enter or Delete has already done
something. When nothing was thrown away, no key was lost in any round.

**Known, not changed:** programs of the same user that connect without a pause
hold up `pause` and `stop` on the command line: about 1 s with 10 of them, and with 100 there
can be an error (numbers of the review). One place is kept for these orders, but whoever connects
waits in one row. The emergency keys do not need the socket.

Four mistakes that no test had noticed have one now: no waiting for the kernel
at the give-back (`no_key_is_doubled_when_the_witness_is_far_behind`, with 700
open files in between), no question which keys are down (`a_release_that_is_lost_without_a_mark_is_found`), keys of a
keyboard that is gone, and a limit of 128 MB for messages. These and twelve more, put back: 16
of 16 seen.

### Found by the fourth outside review (2026-12-26)

Of `3ebe18df`; nothing blocking.

| Finding | Now | Test |
|---|---|---|
| in a hang, emergency keys on two keyboards were forgotten: they were looked at one after the other | in the order of time | `the_emergency_keys_count_across_two_keyboards_in_a_hang` |
| nobody saw which program tells the program in front | `in_front_from` in `status`, and in the error of the others | `the_source_is_named_...` |
| a held key that repeats fills the queue, and "emergency keys" was said | its own reason, `keys_lost` | `if_the_kernel_could_not_keep_...` |
| the loop could wake up and take back what the last look told | the last look keeps the line to the watchdog | `what_the_last_look_tells_is_not_taken_back` |
| four mistakes that no test noticed | seen now | `a_stop_that_takes_long_is_no_hang`, `a_key_that_is_kept_gets_...`, `a_mark_as_old_as_the_open_file_...`, `a_keyboard_that_was_given_back_...` |

**A key could stay down for the other programs** if this process stalled while it took a
keyboard, and a key that went down just before the grab came up within the stall. The others
saw it go down and never saw the release. A tap while keyrx has the keyboard does not end it.
Now the others get the release (`next/os-linux/src/stuck.rs`, `input/hands.rs`): while the
keyboard is still ours, the key goes down once more in the name of the keyboard (we alone see
that), and comes up right after the keyboard is free. The kernel throws a release away if the key
is up already, so the press is needed. The others see **a release and no second press**
(tests `input::tests::hands`). It needs the right to write: `DeviceAllow=char-input rw` in the unit.
Without it `stuck_keys` and the sentence `keys_stay_down` name the key and the way out.

The first repair lost keys. Three causes, each with a test that failed before:

| Cause | Now | Test |
|---|---|---|
| the kernel drops a press of a key that is down, so a tap of the same key while our press was on was gone | its release comes through and is not ours (older than our release): the tap is typed | `a_tap_that_our_own_press_swallowed_is_typed` |
| a report of the keyboard between our keys and our `SYN_REPORT` took them with it, so our press was not known | our presses are told by their time | `our_press_is_found_in_a_report_of_the_keyboard` |
| a pause before the next try forgot the keys that were down | the keyboard is put right before it is let go | `letting_go_puts_the_keys_right_first` |

Only the third was seen as such (in the code); no traced run had it. The first was behind every
lost tap traced, the second is shown by the test on the events as the kernel would hand them out.

**A modifier is never typed from a release alone** (Control, Shift, Alt, Meta). All that is left of
a dropped tap is a release, and a keyboard that says "up" again for a key that is up already leaves
the same: the kernel drops such an "up", but not while our press is on. Typing it opened a menu that
nobody asked for (tests `a_modifier_that_is_said_up_twice_is_not_typed`,
`a_release_alone_is_never_a_tap_of_a_modifier`). The events do not tell the two apart. So a lost tap
of a modifier stays lost. Who can say "up" twice (`drivers/hid`, v7.0, read, not tried on a device):

- **A plain USB or Bluetooth keyboard cannot.** Its reports name every key or modifier each time, but
  `hidinput_hid_event` passes a variable field on only when its value changed (also in v5.15, v6.1
  and v6.8). That holds for NKRO.
- **A driver with a way of its own can**: `hid-apple` passes every report of a key that it translates
  (Fn, swapped Option and Command, and the like). A virtual keyboard that another program feeds can.
- **Left open for letters:** on such a keyboard, a key other than a modifier whose release fell into
  the grab can be typed once more. Other vendor drivers were not read.

**Two limits stay, both set by the kernel** (`drivers/input/input.c`, v7.0):

- `input_get_disposition` passes a key event only if it changes the state of the key, and
  `input_inject_event` shares that state with the keyboard. A key that is pressed while our press
  of it is on, and still held when we release, leaves nothing: no press, and its release is
  dropped, too. (A HID keyboard sends no scan code then either: `hid-input.c` sends it only when
  the state changes.) Test: `a_press_that_is_still_held_when_ours_ends_is_gone_without_a_trace`.
  It takes a second tap of the very key whose release fell into the grab, within the
  milliseconds that giving back takes.
- `evdev_events` hands the events of a grabbed keyboard to us alone, so a release that fell into
  the grab can be told only after the keyboard is free. Who taps the key again before that is
  seen as pressing a key that is down; its release ends it. libinput ignores the second press
  (not tried), so the two taps become one long one. Test:
  `a_tap_before_the_release_could_be_told_joins_the_one_before`.

Measured with up to 20 ms put into the hand-over (one place in three), seeds 1 to 6 with 6
rounds of 40 pauses and resumes each (1,440 of them):

| | before (`cc4b9f80^`) | first repair (`56c29ca5`) | now |
|---|---|---|---|
| taps | 3,828 | 4,190 | 4,022 |
| pressed again while down | 73 | 16 | 6 |
| down at the end | 4 | 0 | 0 |
| typed twice | 0 | 0 | 0 |
| lost | 0 | 28 | 9 |

The keys of this measurement are not modifiers. "Now" with no dropped tap typed at all, as if every
key were one: 4,024 taps, **19 lost**, 9 pressed again, none down.

An earlier, traced run of the repair (3,945 taps): 12 lost, all 12 of the first limit; 4 pressed again,
all 4 of the second; none down at the end. Without the delays all three versions have nothing
stuck, twice or lost (about 2,500 taps each). The added delay of a key is as before
(`tests/latency.rs`, release, two turns each: p50 60 to 107 µs before, 54 to 96 µs now). Lost keys are not zero: the old code lost none and
left keys down, which a desktop repeats for ever. Repairing only modifiers was not chosen: the
limits are the same for them, and a modifier now loses more (above).

**Why taps are still lost, one by one** (`tests/stall/why.sh`, 26 December, seeds 1 to 6): 3,939 taps, 12
lost, and **all 12 are the first limit**: pressed while our press of the same key was on, and still
held when ours ended. No `SYN_DROPPED`, none lost in reading or writing, none by the test. Nothing
can be repaired there: for the kernel the key was down already, so that press leaves no event at all,
and only the kernel decides how long our press is on. Between our press and our release lies
`EVIOCGRAB`, and that waits twice for all processors (`synchronize_rcu` in `evdev_ungrab` and in
`__input_release_device`, v7.0, read) while it holds the lock that `evdev_write` needs, too. So the
release cannot be said earlier, from another thread either. Without any forced stop that took:

| us | n | p50 | p90 | p99 | max |
|---|---|---|---|---|---|
| giving back, nothing else running | 270 | 22,908 | 30,289 | 35,562 | 41,648 |
| giving back, 32 endless loops | 286 | 19,761 | 22,963 | 25,706 | 26,774 |
| last look until taken and read, idle | 103 | 5 | 11 | 28 | 67 |
| last look until taken and read, 32 loops | 117 | 5 | 6 | 8 | 11 |

**After such a loss all is right again**: nothing stays down, and the next tap of the key arrives
(the test of the first limit asks for both).

**When it can happen.** Only while a keyboard changes hands (start, `resume`, the end of a pause, a
keyboard plugged in), never while keyrx simply runs. All of this has to come together: a key goes
down between the last look and the grab; it comes up while the keyboard is ours; and the same key
goes down again within the some 23 to 42 ms of the return and stays down past its end. Down, up and
down again takes a hand longer than that (the typist below needs 70 ms or more), so this process has to be
stopped at that very place as well.

| Typing | Forced stops | Pauses and resumes | Taps | Lost | Down at the end |
|---|---|---|---|---|---|
| keys of 0.5 to 25 ms | up to 20 ms, one place in three | 1,440 | 3,939 | 12 | 0 |
| a quick typist (down 40 to 120 ms, one key in three twice) | the same | 1,440 | 464 | 0 | 0 |
| the same typist | up to 100 ms | 720 | 590 | 1 | 0 |
| keys of 0.5 to 25 ms | none, idle and 32 loops | 880 | 1,671 | 0 | 0 |

**In daily use, an estimate and not a measurement:** somebody types 5 keys a second just while the
keyboard changes hands. A press falls into the gap of at most 67 us once in 3,000 times. If then the
process were *always* stopped for long enough, and one key in 30 were the same as the one before (an
assumption), one tap would be lost in about 90,000 changes of hands during typing: with 10 of
them each day, all while typing, one in some 25 years. A stop inside the gap makes the gap longer; none was seen in
220 (at most 67 us). How often a real computer stops a process there is not known: `?`.

Not tried: libinput, X11, a Wayland desktop and the console; a real keyboard. A process that ends
between two tries leaves its stuck keys.

To measure again: `next/os-linux/tests/stall/measure.sh [COMMIT]`, with reasons `why.sh`.
Do not print from the worker for it: when its output is closed, it panics.

**What the user decides in a trial stays after it.** `fuzz` with seed 9029 failed in 11 of 14 runs: after
the emergency keys a trial began, `keyrx resume` came during it, and when the trial ended the keyboard was
left alone again, as it had been when the trial began. In the same way a pause in a trial was not told to
the watchdog, so after a crash the keyboard would have been taken. Emergency keys, pause and resume now go through one
function (`Service::decided`; `what_the_user_decides_in_a_trial_stays_after_it`).

### Escape on a computer with too much to do (2026-12-25)

The packaged program failed the test of the five seconds once, at load 12. That
test keeps Escape down, so the service did let go, but later than the 50 ms the
test allowed: two files of a keyboard were closed one after the other, and the
kernel takes up to some 15 ms for each. With the times of the kernel the release
came 21 to 50 ms after the 5 s; now 11 to 23 ms, and 17 to 23 ms in `safety`.

Looking for it showed something worse. `tests/overload.rs` holds Escape for 4.7,
5.01 or 5.06 s with endless loops beside it. If the service got to run only after
the release, it forgot the hold: **Escape was held for 5.06 s and the rules stayed.**
24 tests of up to 6 rounds each (they stop at the first failure), on 16 threads:

| Loops beside it | packaged (`8d48a675`) | before the repair | now |
|---|---|---|---|
| 0 | 0 failed | not run | 0 failed |
| 24 | 1 failed | not run | 0 failed |
| 64 | 3 failed | 6 failed | 0 failed, three times |

Now each key that is read asks first whether the five seconds were over when it
was typed. The watchdog never ended the service in the rounds that were looked at.

`tests/fuzz.rs`: random typing with crashes, frozen workers, pauses, trials and
killed clients. 30 rounds
(`ROUNDS=30 SHOW=1 scripts/uinput-tests.sh fuzz`, repeated after the second review):
no key stayed down.

All tests of the table but the last were seen failing with the mistake put back (24 changes;
2026-12-25), also: memory images on, no `mlockall`, a pipe that blocks, messages
that nobody reads, no lock on the folder, files written through a link, idle
connections that stay, nothing released at a change. Three tests were too weak
at first: the one for Ctrl+Z only typed, the one for the pipe hung instead of
failing, and the fuzz mostly rested with the emergency keys pressed.

## Measured

Ryzen 9 6900HX (16 threads), kernel 7.0, 2026-12-25, `SHOW=1
scripts/uinput-tests.sh`. The computer was **not idle**: other builds ran.

| From | To | Time |
|---|---|---|
| both Ctrl and Esc | plain keyboard | 0.3 to 2.3 ms |
| `kill -9` of the worker | plain keyboard | 0.8 to 17.6 ms: the kernel takes its time to close a file |
| `kill -9` of the worker | rules work again | 0.9 s (0.5 s of it on purpose) |
| `kill -9` of the watchdog | plain keyboard | 0.6 to 16.9 ms; worker frozen too: 0.8 to 9.1 ms |
| `SIGSTOP` of the worker | plain keyboard | 1.98 s (limit 2 s) |
| `SIGSTOP` of the watchdog | plain keyboard | 1.90 s with a limit of 0.4 s; about 10 s with 2 s (not measured) |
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

After the repairs of the review (2026-12-25, load about 12): p50 43.1, p99 77.7;
recording 44.1 and 773.3. An earlier run, busy like the one in the table: p50 52.0, p99 978.5; recording 46.5 and 941.5.
After the second review (load about 8): p50 39.5, p99 70.8; recording 44.5 and 631.2.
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

The commands try `/run/keyrx-USER/control.sock` (the unit), then
`$XDG_RUNTIME_DIR/keyrx-next/control.sock` (`keyrx run` by hand); with `--socket` or
`KEYRX_SOCKET` only that. In code: `Folders::sockets` with
`Platform::installed_socket`; the app uses the same. Mode 0600, and the
service asks the kernel for the user of every connection. One JSON object
per line. `next/host/src/protocol.rs` is the only definition; use its types.
The version stays 1 until the first release; a new field or a new word in a list
can come at any time and has to be ignored.

```
-> {"v":1,"id":7,"ask":"use","profile":"work"}
<- {"v":1,"id":7,"ok":{"is":"trial","profile":"work","seconds":15.0,"notes":[]}}
<- {"v":1,"id":7,"ok":{"is":"trial_ended","profile":"work","kept":true,"because":"kept"}}
-> {"v":1,"id":8,"ask":"check","profile":"bad"}
<- {"v":1,"id":8,"error":{"kind":"bad_profile","message":"...","problems":[...]}}
```

| ask | with | ok is |
|---|---|---|
| `status` | | `status` |
| `news` | | `news` now and after every change |
| `rules` | | `rules`: those that are running, with their ids |
| `rules_of` | fingerprint | the same for the rules with this fingerprint, if they run or an earlier part of the recording of this connection has them |
| `devices`, `profiles` | | `devices`; `profiles` with the `form` of each |
| `check` | profile | `checked` |
| `use` | profile | `trial` now, `trial_ended` later |
| `keep`, `back`, `pause`, `resume`, `lock`, `stop` | | `done` |
| `plain_keys` | on | `done` |
| `set_app` | names, because, reason | `done` |
| `record` | on, japanese | `done` for off; for on `confirm_on_keyboard` now, `record_began` or `record_refused` later, then `record_ended` |
| `why` | all_keys, japanese | `why`, only where `record` was asked |
| `save` | all_keys, confirmed | the same: `saved`, or `confirm`: ask the user first |
| `input_method` | on, language | `done` |

**What ends with its connection**: a trial, `plain_keys`, `set_app`, `news`, and
`record`. Keep one connection open for as long as the window lives. At most 8
programs can be connected; one that asks nothing in its first 10 s is cut off.
One more gets in for `status`, `pause`, `resume`, `back`, `lock`, `stop` and `record`
off (anything else is the error `busy`), until the next one comes, 0.1 s at least.

### news and status

```
-> {"v":1,"id":2,"ask":"news"}
<- {"v":1,"id":2,"ok":{"is":"news","status":{
     "version":"1.1.0","mode":"remapping","profile":"work",
     "running":{"profile":"work","form":"toml","on_trial":true,"rules":12,
                "fingerprint":"9c1185a5c5e9fc54"},
     "returns":null,"trial_seconds_left":15.0,"keyboards_held":1,
     "keyboards":[{"name":"USB Keyboard","state":"held","problem":null}],"layers_on":[],
     "recording":false,"recording_for":null,"recording_seconds_left":null,
     "recording_notice":null,"record_seconds_left":null,"session":"present",
     "crashes_in_a_row":0,"notes":[]}}}
```

- The same id again after every change of anything but `layers_on` and the
  seconds, which only count down. `status` answers the same object with
  `"is":"status"` beside its fields.
- `keyboards` is what `devices` answers: every keyboard that is plugged in, used or
  not. So news also come when one is plugged in, pulled out, or not used any more.
- `returns` has the shape of `running`: during `plain_keys` the rules that come back
  afterwards, also when a trial begins or ends meanwhile; `null` in every other mode.
- `running` is what the keys go through now: `null` in every mode but `remapping`.
  `profile` is also said while paused. Two equal `fingerprint`s mean the same
  rules, whatever the file says meanwhile.
- `mode`: `remapping`, `no_profile`, `paused`, `emergency`, `pass_through`
  (crashed too often, or crashes cannot be counted), and new: `plain_keys`.
- `recording_for`: the program that records, `recording_seconds_left` until it ends;
  `recording_notice`: whether keyrx itself shows on the screen that somebody
  records or asks to.
- `in_front_from` (missing while nobody does): the program that says which one is in front,
  its file and process id, as in `recording_for`.
- `session`: `present`, `away` (locked, or another user is in front), `unknown`
  (there is no logind to ask).
- `rules_off` (missing when there are none): the blocks of the profile, and the rules with a condition, that name a
  keyboard on a system that cannot tell keyboards apart, as
  `{"match","rules","places":[{"file","line",..}],"because"}`. `notes` says each as a sentence.
- `stuck_keys` (missing when there are none): names of keys such as `LCtrl` that stay down because
  the system takes no release from keyrx now. Pressing and releasing the real key once
  helps. Only Windows says this.
- `other_remappers` (missing when there are none): programs that change keys, too,
  by the names people know. While one runs that the user did not allow, `mode` is
  `standing_by` and no keyboard is used; `resume` means "use it anyway". Only Windows
  says this: Linux gives a keyboard to one program.

### plain_keys

`{"ask":"plain_keys","on":true}` gives the keyboards back for a field that listens to
keys as they are printed. It ends with `"on":false` or with the connection, also
when the program crashes. A recording goes on, without those keys. It is not the pause of the user: `paused` and
`emergency` win over it, and `resume` does not end it. Several programs can ask;
the last one that ends it brings the rules back. A trial goes on meanwhile.

### record: confirmed on the keyboard, for one connection

```
-> {"v":1,"id":3,"ask":"record","on":true,"japanese":false}
<- {"v":1,"id":3,"ok":{"is":"confirm_on_keyboard","keys":["Enter","Space"],
     "hold_seconds":1.0,"seconds":15.0,"notice":true,
     "text":"To allow a recording, hold Enter and Space together for one second."}}
<- {"v":1,"id":3,"ok":{"is":"record_began","seconds":600.0}}
<- {"v":1,"id":3,"ok":{"is":"record_refused","because":"time"}}        (instead)
<- {"v":1,"id":3,"ok":{"is":"record_ended","because":"time"}}          (at the end)
```

- **It belongs to the connection that asked.** Only there `why` and `save` are
  answered (elsewhere: `not_recording`), and it ends when that connection closes.
- **It ends after 10 minutes.** To go on, send `record` on again while it runs:
  the same question, and when it is confirmed the 10 minutes begin anew and
  nothing is forgotten. If nobody confirms, it runs to its end. (Before,
  `record_began` came at once.)
- `because`: `time`, `asked` (record off, or the connection closed), `away`,
  `stopped` (pause, emergency, ...; while it waits for the two keys also a new profile). Everybody can end it:
  `record` off, `lock`, `pause`, the emergency keys, the key Pause.
- **Other rules do not end it.** A trial that begins or ends starts a new part; the
  parts before stay, each with its rules: see `why`.
- **keyrx shows a notice of its own**, in English or with `japanese` in Japanese:
  the file and process id of the program that asks, that the two keys allow it to
  read what is typed, and later that it records. So a false reason in a window of
  that program ("hold these keys to go on") stands beside the true one.
  `notice` false: it could not be shown (no notification service, or no answer
  within 1 s). Then that program is the only one who says anything; `text` and
  `keyrx status` say so.
- Errors at once: `not_recording` (no keyboard is held, the session is away, or it
  cannot be known), `busy`: another program waits for the keys or records, or the
  last question was not confirmed. After such a refusal nobody can ask for 2 s,
  then 4 s, up to 5 minutes; a confirmation, or 15 minutes without a question,
  forgets that. `message` says how long.

Other programs cannot fake these keys: only the service reads the keyboard. Not
Enter alone, because a program could ask again and again until somebody holds
Enter for another reason. The two keys are not typed. A key that was kept
because it could be one of them counts from its real press afterwards.

On the command line `keyrx record` stays and takes `why`, `save FILE`, `more` and
`stop`, one per line; the commands `keyrx why` and `keyrx save` are gone.

### rules and why: ids instead of text

A rule is `{"block":B,"rule":R}`: the place in the running rules, counted from 0.
Ids are only good for one `fingerprint`.

```
-> {"v":1,"id":4,"ask":"rules"}
<- {"v":1,"id":4,"ok":{"is":"rules","fingerprint":"9c11...","layers":["nav"],
     "text":"version = 1\n...","blocks":[{"match":"*","rules":[
       {"keys":["CapsLock"],"place":{"file":"work.toml","line":5}}]}]}}
<- error `no_profile` if none is running

-> {"v":1,"id":5,"ask":"why","all_keys":false,"japanese":true}
<- {"v":1,"id":5,"ok":{"is":"why","fingerprint":"9c11...","cards":[...],
     "places":[{"file":"work.toml","line":5}],
     "rules":[{"block":0,"rule":3}],
     "facts":[[{"at":0,"what":"matched","rule":{"block":0,"rule":3}},
               {"at":182000,"what":"decided","outcome":"hold","why":"time_up",
                "after":200000,"limit":200000,"rule":{"block":0,"rule":3}},
               {"at":182000,"what":"layer","layer":"nav","on":true}]],
     "in_the_middle":false}}
```

`cards`, `places`, `rules` and `facts` have one entry for each key, in the same
order; `places` and `rules` can be `null`. `text` is the rules as a settings file,
read with `keyrx-profile` it has the same ids. `facts` are the decisions of the
engine, in order, without words; the code is `next/journal/src/facts.rs`. `at`
counts from the start of the recording in microseconds, like `pressed` of a card.
Every fact also has `n`, which counts the facts of all keys in the order they
happened; a fact about two keys is in both lists with the same `n`. The words of
`what` and their fields:

| what | fields |
|---|---|
| `input`, `repeat`, `resumes` | key, press |
| `waits` | key, press, behind, keyboard, chord: whether `behind` waits for a chord |
| `still_counts` | key, keyboard, chord_of: the first key of its chord, or null if it was down before; in the list of the key it counts for |
| `in_time_for` | modifier, keyboard: of a one-shot key whose time ended while this key waited |
| `skipped` | rule, term (number of the condition that does not hold), unknown: true if nobody knew whether it holds, because the program in front was not known |
| `matched` | rule |
| `passed_through` | key, was_tap: null, or the key that would have switched the layer on: key, keyboard, why and other as for `decided`, rule and term (not used because of it) |
| `released_as_pressed` | key, rule or null |
| `gathers` | key, within |
| `alone` | key, why: `time_up`, `released`, `other_key`, `too_many_waiting`; other: key or null; keyboard: of `other`, only for `other_key`; with: the keys that waited, itself first; chords: rules that could still have come of it, at most 10; taken: those of them that lost a key to another chord |
| `too_late` | key, first, rule, after, within: `key` came `after` µs after `first`, too late for the chord; in both lists |
| `joins` | key, rule, first |
| `chord` | key |
| `decided` | key, rule, outcome: `tap`, `hold`, `nothing`; why: `released_early`, `time_up`, `other_key_typed`, `same_hand`, `just_typed`, `too_many_waiting`; other: key or null; after, limit; ago, pause: only for `just_typed` |
| `layer` | layer, on |
| `layer_shared` | layer |
| `latched` | modifier |
| `not_latched` | modifier, why: `used`, `used_elsewhere`, `held`, `pressed_again`; after, limit: only for `held` |
| `outlasts` | modifier, behind, keyboard |
| `unlatched` | modifier, why: `used`, `cancelled`, `pressed_again`, `time_up` |
| `sent`, `shared` | key, press |
| `again` | key |
| `unplugged` | none: the keyboard was pulled out while the key still waited, so it is never decided; the last fact of such a key |
| `rules_changed` | none: other rules came while the key was down, see below; the last fact of such a key; no `n` |

Without `all_keys` a key that decides nothing is `"•"` here as in the cards.

**When the rules changed meanwhile.** The fields above are about the keys typed since
then. The keys before are in `before`, which is missing when there are none: one part for
each set of rules, oldest first, with the same fields and two more.

```
<- {"v":1,"id":5,"ok":{"is":"why","profile":"work","fingerprint":"9c11...","begins":9400000,
     "cards":[...],"places":[...],"rules":[...],"facts":[...],"in_the_middle":false,
     "before":[{"profile":"new","fingerprint":"77ab...","begins":0,
                "cards":[...],"places":[...],"rules":[...],"facts":[...],
                "in_the_middle":false,"changed_at":8100000,"changed":"trial_ended"}]}}
```

- Each part is explained, and without `all_keys` masked, **by the rules in force then**.
  `rules` in it are ids of its own `fingerprint`; `rules_of` gives those rules as long
  as the part is there.
- `changed`: how these rules ended, `trial_began` (others were tried) or `trial_ended`
  (those from before came back). `changed_at` counts like all times in this part.
- `begins`: from the beginning of the oldest part to that of this one, so
  `begins + pressed` orders the keys of all parts.
- A key that was down at the change gets the fact `rules_changed`: keyrx released it
  then. If it still waited it stays `undecided`, with "Never decided: the rules changed."
- `profile` is `null` and `fingerprint` empty where no rules were in use (a first trial
  that nobody kept).
- `save` has `before`, too: `[{"recording","profile","changed"}]`, one file for each part,
  since a recording is tried with one set of rules. `recording` is the latest part with a
  key in it, `profile` its rules, and `readable` counts for all of them. `keyrx record`
  writes `NAME`, `NAME.before-1`, ...
- Nothing else about privacy changed: 2 minutes and 10 minutes count over all parts, and
  whatever ends a recording forgets all of them. At most 8 changes are remembered.

A key that still waits when `why` is asked is `undecided`; before 2026-12-26 it was
explained as if its time were over.

### set_app

`{"ask":"set_app","names":["firefox"]}`: the class of the program in front, for rules
that ask for it, never a title. `keyrx apps` says it; the app does not have to.

- `"names":[]`: no window has the keyboard. With `"because":"..."` it is **not known**,
  for this reason, and names do not count.
- It counts for **10 s**. Say it again every 3 s, also when nothing changed.
- The first connection that says it is the only one until it closes or is silent
  for 10 s; another gets the error `busy` with the reason `apps_taken`, which names the first.
  A second desktop session of the same user is such another one.
- `status` has `app_rules_off` while the profile has such rules and the program is
  not known: `{"rules","places","because","reason"}`. `rules` are off: all that ask for
  the program, those for all programs but some (`app = "!x"`), too.
  `notes` says it as a sentence, so `keyrx status` shows it. Without such rules nothing is said.

### Sentences

Every sentence of the service that a user can see is there twice: as English text and
as a `reason`, an object with a `kind` and facts, so that a window can say it in its
own language. The text is made from the reason (`next/host/src/protocol/reason.rs`), so
the two cannot differ.

| where | text | the same as a kind |
|---|---|---|
| `keyboards[]`, `devices[]` | `problem` | `reason` |
| `status` | `notes[]` | `reasons[]`, in the same order |
| `rules_off[]`, `app_rules_off` | `because` | `reason` |
| `error` | `message` | `reason`, beside the `kind` of the error |
| `set_app` (to the service) | `because` | `reason`, which counts more |

`{"kind":"no_right","path":"/dev/input/event3"}`. A field is missing where there is
nothing to say. **For a kind that a window does not know it shows the text**: new ones
can come at any time.

| kind | facts | in English |
|---|---|---|
| **a keyboard could not be taken** | | |
| `another_keyrx` | | another keyrx uses it |
| `no_right` | `path` | no right to read it: group and udev rule |
| `held_by_another` | | another program holds it |
| `gone` | | it is gone |
| `cannot_read` | `path`, `detail` | the words of the system |
| `cannot_lock` | `detail` | the lock against a second keyrx cannot be made |
| **what the user should know** | | |
| `emergency_keys` | | no keyboard is used until `resume` |
| `keys_lost` | | the same: it hung, and nobody can say whether they were pressed meanwhile |
| `crashed` | `times` | it touches no keyboard until `resume` |
| `crashes_not_counted` | `detail` | the same |
| `stands_by` | `programs` | they change keys, too, so keyrx does not |
| `beside` | `programs` | they change keys, too, and keyrx does |
| `kept_unreadable` | `detail` | the kept profile cannot be read |
| `kept_damaged` | | choose one again |
| `kept_changed` | `profile` | its file is another now; the kept version is in use |
| `kept_unusable` | `profile`, `because` | the same, the file cannot be used; `because` is a reason |
| `rules_off` | `match`, `rules`, `places`, `because` | rules for one keyboard are off; `because` is a reason |
| `program_unknown` | `rules`, `places`, `because` | rules that ask for the program are off; `because` is a reason |
| `keys_stay_down` | `keys` | they are up, but other programs did not see it, and keyrx may not write to the keyboard: `keyrx pause`, tap them, `keyrx resume` |
| **the program in front is not known** | | |
| `apps_not_running` | | `keyrx apps` does not run in the desktop session |
| `apps_ended` | | it has ended |
| `apps_silent` | | it does not answer |
| `not_asked_yet` | | the desktop was not asked yet |
| `gnome_wayland` | | GNOME on Wayland tells it to no program without an extension |
| `kde_desktop_file` | | `keyrx-apps.desktop` has to be in `/usr/share/applications`, or this version of KDE tells it no more |
| `kde_switched_off` | | `--without-kde` |
| `desktop_tells_nobody` | | this desktop does not tell it |
| `desktop_silent` | | the desktop does not answer |
| `no_window_manager` | | X11: none runs that tells it |
| `window_manager_silent` | | X11: it does not tell it |
| `program_without_name` | | the window in front does not say whose it is |
| **a request failed** | | |
| `service_ends` | | the service is ending |
| `keys_do_not_answer` | | the part that handles keys does not answer |
| `apps_taken` | `program` | that one says already what is in front |
| `ask_again_later` | `seconds` | nobody confirmed the last question to record |
| `record_taken` | | another program records |
| `record_asked` | | another program waits for the two keys |
| `no_keyboard` | | nothing to record: the keyboards are untouched |
| `session_away` | | locked, or another user is there |
| `session_unknown` | | no logind |
| `records_nothing` | | this connection has no recording |
| `no_rules` | | no rules are running |
| `rules_unknown` | | for `rules_of`: no such rules |
| `no_trial` | | no profile is on trial |
| `no_such_profile` | `profile`, `folder` | |
| `profile_has_problems` | `profile` | the `problems` stand beside it |
| `profile_slow` | `profile`, `limit_ms` | it took longer to read |
| `profile_reading` | | another profile is still being read |
| `too_many_programs` | `most` | too many are connected |
| `cannot_keep` | `detail` | the kept profile cannot be written |
| **anything else** | | |
| `other` | `detail` | the words of the system or of another program |
| `unknown` | | from a newer program |

**Only in English still**: `detail` from the system; the `problems` and `notes` of a
profile (they come from `keyrx-config`, not from the service); lines that are not
JSON or not a request; everything Windows says of its drivers and hook (`other`, for whoever has
`next/os-windows`: give each a kind there); and what is said before there is a
socket, in the journal of the system. Other words have kinds since long: `mode`, `state`,
`session`, `because` of `trial_ended` and `record_ended`, and the cards of `why`, which
the service writes in Japanese itself.

## Which program is in front (decided 2026-12-25)

The older design documents only say that the host tells and the engine never asks.

**One process of the user, `keyrx apps`**, started with the desktop session. Not in
the service: that one holds the keyboard, has no way to the desktop on purpose, and
runs before anybody signs in. Not in the window of keyrx: that is mostly closed. It
connects to the service like any other program and says `set_app`.

| Desktop | Source | |
|---|---|---|
| X11 | `_NET_ACTIVE_WINDOW` of the root window, then `WM_CLASS` of that window, the second word (the class) | every window manager that follows EWMH |
| Wayland: sway, labwc, Hyprland, river, Wayfire, niri | `zwlr_foreign_toplevel_manager_v1`: `app_id` and "activated" | meant for programs like this |
| Wayland: KDE | `org_kde_plasma_window_management`: `app_id` and "active" | no extension. Up to some 6.x KWin shows it only to a program whose `.desktop` file asks for it (`X-KDE-Wayland-Interfaces`); in today's source only programs in a sandbox are refused. Its description says "regular clients must not use this protocol", so **it can break with any update of KDE**. `keyrx apps --without-kde` (or `KEYRX_WITHOUT_KDE=1`) does not use it |
| Wayland: GNOME | **nothing without an extension** | `org.gnome.Shell.Introspect` answers only the portals, and Mutter has none of the two protocols. `keyrx apps` says so |

Sources: [KWin 6.3](https://github.com/KDE/kwin/blob/Plasma/6.3/src/wayland_server.cpp)
and [today](https://github.com/KDE/kwin/blob/master/src/wayland_server.cpp),
[plasma-window-management](https://github.com/KDE/plasma-wayland-protocols/blob/master/src/protocols/plasma-window-management.xml),
[wlr-foreign-toplevel](https://github.com/swaywm/wlr-protocols/blob/master/unstable/wlr-foreign-toplevel-management-unstable-v1.xml),
[GNOME introspect.js](https://github.com/GNOME/gnome-shell/blob/main/js/misc/introspect.js).
On Wayland X11 is not asked instead: there it only knows the X11 programs. Rejected:
an extension for GNOME (decided for now: none; `status` says `gnome_wayland`);
the accessibility bus (it would have to be switched on and shows far more).

- **Only the class leaves it.** Titles are never asked for on X11; the Wayland
  protocols send them unasked, and they are skipped unread. Nothing is written to a
  file. So a rule that hopes for a title (`!*private*`) never matches one.
- **One source at a time**, the first connection; the others are told `busy`. Any program of the user
  can be the first, and keeps the place while it repeats itself. So `status` names it
  (`in_front_from`), and the error names it to the others.
- **On KDE it opens something**: KWin tells its windows only to programs with such a desktop
  file. `keyrx apps --show` prints the class to whoever starts it, so with keyrx any program of the user
  can learn it. Without the file (or with it removed) that is closed, and these rules are off.
- **Never the last program for ever.** What it says counts for 10 s; it looks
  again and repeats it every 3 s, each time after an answer of the desktop. If the
  process dies, hangs, or the desktop does not answer, the program is not known.
- **Not known**: rules with `app = "x"` are off, and `status` says how many, where
  and why. So are rules with `app = "!x"`: a rule may not act where it is not known to
  be allowed (decided 2026-12-26; how to write each wish: `22-changed-behaviour.md`, D).
  A window that does not say its name is not known either (`program_without_name`). **No
  window in front** is known: there `!x` applies.
- **The interface for every system** is `keyrx_host::in_front`: an `Eye` with one
  function, `look`. A system says where it runs: in a process of its own
  (`keyrx apps`), or on a thread of the service, which is right for Windows, where
  the service is a program of the user already.
- **To try it**: `keyrx apps --show` prints the names, only there; that is also how
  to find the name for a rule.
- **To switch KDE off**: copy `keyrx-apps.desktop` from `/etc/xdg/autostart` to
  `~/.config/autostart` and add `--without-kde` to its `Exec` line. The protocol is then not
  even bound; rules for single programs are off on KDE, and `status` says why
  (`kde_switched_off`). If an update of KDE breaks it, the rules go off by themselves, with a
  reason: a missing protocol is `kde_desktop_file`, a refusal ends `keyrx apps` (`apps_ended`).
- **To start it**: `next/os-linux/system/keyrx-apps.desktop` belongs into
  `/etc/xdg/autostart` and, for KDE, into `/usr/share/applications`. sway and i3 do not
  read the first folder without help: `exec keyrx apps` in their configuration.
- No library: about as much of the X11 and Wayland protocols as is needed, like the
  D-Bus part, so that nothing comes into the program that also reads keys.

**Tested** (2026-12-25) by `scripts/uinput-tests.sh in_front`, in a container with
Xvfb and Openbox, sway 1.10.1, KWin 6.3.6 and Mutter 48.7, none with a screen, and
xterm or foot as programs: windows open, close and come back to the front, the desktop is stopped and
goes on, and is killed; KWin with and without the desktop file; Mutter gives the
reason. On X11 also with the service and a pretend keyboard: the rule follows the
window, is off 9.6 s after `keyrx apps` was stopped and 3 ms after it was killed, and comes
back when the service itself starts again. No title and no name was in any file.
**The 2 of 42 late runs of 2026-12-25 have two causes**, both seen again on 2026-12-26:

- `keyrx apps` gave up when the desktop did not answer within 4 s **at its start**, and nothing
  starts it again: on a slow sign-in the rules for single programs would have been off for the
  whole session. That was a fault of keyrx (seen with sway, 1 of 3 runs with cold files and six
  writers on the disk). Now it goes on asking and says `desktop_silent` meanwhile; a test stops
  sway and Xvfb for 9 s before it starts.
- A program that opens its window in the first 0.3 s of Openbox needs 5.03 s (`xterm` alone,
  without keyrx: 0.01 to 0.1 s after Openbox 5.03 s, before and after that 0.03 s), and the test
  waited 5 s. The tests now wait for the program first and measure keyrx from then on.

A third one, only in the tests: of several Xvfb that start at once some end, because each wants
to make `/tmp/.X11-unix`. The tests make that folder first.

**Not checked**: a real desktop with a person in front, Hyprland, river, niri, Wayfire, KDE 6.4 and later,
GNOME Shell itself (Mutter alone was asked), several screens, programs in a sandbox.

## Privacy

- The recorder is off after every start. It forgets when it is switched off, on
  `lock`, on `pause`, at the emergency keys and at the key Pause.
- It starts only when somebody holds two keys on the keyboard, and ends when the
  session is locked or not in front, when the program that asked is gone, or after
  10 minutes. Only that program can ask for what it has.
- What it keeps is in memory only: no swap (if the unit allows it), no memory
  image, no other program of the user can look into the two processes.
- Tests: no file, no answer and no message contains what was typed until
  somebody saves it; while typing, the process writes the same number of bytes
  with and without recording.

## How to run it

```
scripts/uinput-tests.sh                      # all; root only inside a container
SHOW=1 scripts/uinput-tests.sh safety        # one file, with its numbers
SHOW=1 scripts/uinput-tests.sh --release latency
cargo test -p keyrx-host                     # needs nothing
cargo test -p keyrx-os-linux --test session  # dbus-daemon, python3-dbus, python3-gi
```

By hand: `keyrx devices`, then `keyrx run --device "NAME"`. Without a name it
refuses. Rights and the unit: `next/os-linux/system/README.md`.

`keyrx@.service`: `systemd-analyze verify` finds nothing, `systemd-analyze
security --offline=yes` says 0.8 (safe). `udevadm verify` only says that the group
`keyrx` does not exist here.

**An older `99-keyrx.rules` can stay.** Its rule comes after ours and gives
`/dev/uinput` to the group `uinput`. A final assignment (`GROUP:=`) in our rule would
win but take the device from the old daemon, so the unit is in both groups, and
`keyrx.sysusers` makes both. `udevadm test` with both files, in a container without
the device: ours sets `keyrx`, then the old one `uinput`. If another rule wins, the
start error names its file and the lines to add (`next/os-linux/src/rights.rs`).
The unit runs on a
real system: "On two real desktops". The watchdogs are a chain: key loop, then the watchdog of keyrx
(2 s), then systemd (30 s, longer than the slowest start), which only matters if
the watchdog of keyrx freezes.

## The sign "K" and the settings page (2027-01-02)

Crate `next/os-linux-tray`, program `keyrx-tray`, in the package `keyrx-service`.
Windows, macOS and Linux show one page and one menu.

| | One for all three | Of Linux alone |
|---|---|---|
| page | `next/app/src/view`, its server `next/settings`, what it asks: `viewer` in `next/os-windows-tray` | `src/view/system.ts`: the folder, the names of four keys, the words for the permission |
| menu | `next/settings/menu.json`, the picture of the K | the entries for the permission and for a service that is stopped |
| sign | | StatusNotifierItem over D-Bus (`ksni`), no GTK |

- **A desktop without a place for signs** (GNOME as it comes) has "KeyRx" in the list
  of programs. It opens the page; a right click has pause, resume, start and stop.
- **The page is a process of its own**, so it stays when the K is hidden. It listens
  on 127.0.0.1 with a token in the part of the address that a browser keeps, and
  closes a connection of another user of the computer (`next/settings/src/peer.rs`).
- **The permission is one step**: `keyrx-setup`, by `sudo` or by the question of the
  desktop (`pkexec`). It writes the keyboard to `/etc/keyrx/USER.conf`, loads
  `uinput` and enables `keyrx@USER`. The user joins **no group**: only the
  service may read keyboards. Afterwards a rule for polkit lets this user start the
  own unit while sitting at the computer. `keyrx-setup --off` takes it back.
- **Differences are found by a test**: `next/os-macos/tools/menu/parity.mjs` opens the
  three pages on the same pretend service and compares words and pictures, and
  saves and undoes a change in each. Chromium draws up to 8 pixels differently on a
  busy computer, also between Windows and macOS; one changed letter is about 120.

### On two real desktops

Debian 13 in a virtual machine (QEMU), with the .deb and the keyboard of the
machine. A user with `sudo`, in no other group.

| | GNOME 48, Wayland | Xfce 4.20, X11 |
|---|---|---|
| ready after the install | "KeyRx", one password, page is open | (same user, already ready) |
| K | no place for it, entry in the list of programs | by itself after the sign-in |
| a key changed with the mouse in the page | Q typed Z in the text editor | the same after the restart of the computer |
| pause, resume, stop, start | right click on the entry, no password | menu of the K, no password |
| Ctrl+Ctrl+Esc | | K, menu and notice say so |
| restart of the computer | unit active by itself, `NRestarts=0` | the same |
| two keyboards | a list to choose from; only the chosen one is taken | |

A layout of the old daemon with 288 rules, converted by `next/migrate`, typed what it
should (11 keys by hand; by `keyrx-migrate` 3.9 million events without a difference).
After `apt purge` the files, groups and units are those from before the install, but
for the layouts of the user and what the desktop itself wrote.

Found there and put right: `/dev/uinput` stayed with root until something loaded
the module; after a purge it belonged to the number of a deleted group; `keyrx apps`
went on after the removal; the notice stayed on Xfce.

### Found by the outside review (2027-01-02)

A keyboard may have any name, and a name with a line break wrote a second setting,
`LD_PRELOAD` for one, for the service that may read every keyboard:
`keyrx-setup` refuses it (`scripts/release/boot/inside.sh` tries it). Smaller: the
page ended with the K; a browser that failed after a second told nobody; a file
without a keyboard counted as the permission; a failed `keyrx-setup` did not start
a service again that had run without being enabled.

**Not checked**: a keyboard made of plastic, KDE, GNOME of Ubuntu with its
extension for signs, polkit of Ubuntu 22.04 (0.105, it reads no rules in
JavaScript, so starting the service probably asks for the password there), pressing a
key to say which keyboard it is (the page of Linux has no button for it).

## Not done, and known limits

- **Escape while the service is restarted**: if the computer is so busy that the
  watchdog ends the service (2 s without a sign of life), the keyboard is plain at
  once, but the time Escape was held before does not count for the next worker.
  When all keys are up the rules come back; hold Escape again. Not seen in the tests.
- **Screen lockers that tell nobody** (i3lock, swaylock by themselves) are not
  noticed; `loginctl lock-session` or `keyrx lock` is. Tried with a pretend
  logind, and read once from the real one of um690-01, which has only remote
  sessions. **Not checked** with the locker of a real desktop.
- **What the notice cannot do.** It names the program by its file: a script is
  only seen as its interpreter, and a program can start a harmless one that keeps
  the connection. Another program of the user can take the notice away or cover
  it, as with every notice of the desktop. Without a notification service there is
  none. Seen on Xfce, which leaves it until it is taken away: the sign "K" does
  that when the rules come back.
- A program with the right to make devices (`/dev/uinput`) could press the two keys
  itself if every keyboard is chosen or it uses the same name.
- **A key in the moment of taking**: if the process is stopped by a busy computer
  between two calls to the kernel for longer than a whole keystroke that began in
  the microseconds before, other programs see its press but not its release, until
  the key is pressed again. Putting it right would need the right to write to
  keyboards, which the unit does not give.
- Several seats: a recording is only possible for who sits at `seat0`.
- With `--all-keyboards` in two services at once, a keyboard that neither has seen
  goes to the faster one, and stays there.
- **LEDs**: nothing is done with them, like in the old daemon. CapsLock on a
  taken keyboard does not light up.
- **Input method**: only by the message `input_method`.
- **Not moved from the old daemon**: a minimum time of 5 ms between press and
  release for some games. On a text console keys do not repeat, as before.
- Absolute axes of a keyboard (a touchpad in the same device) are not passed on,
  so such devices are not listed.
- Both processes stopped with `SIGSTOP` at once: only systemd notices, after 30 s.
  A process that hangs inside the kernel cannot be killed by anybody.
- When the output is removed, a program that reads slowly may miss the last
  releases; the kernel drops them. Desktops release the keys of a removed
  keyboard themselves.
- Rules that share a layer between two keyboards were only tested with the fake.
- Real keyboards, suspend, and days of use: **not checked**.
- Windows: `29-windows-host.md`. What a system brings beside the keys (two processes
  that watch each other, the line to the CLI and the app) is the trait
  `platform::Platform`; the part for Unix is `keyrx_host::unix`. macOS: nothing was run.

## Progress

2026-12-25: stage 1 of the host is complete, with `keyrx-profile` for both forms;
the findings of three outside reviews are repaired; news, plain keys, rule ids and
the program in front are on the socket, and `keyrx apps` tells it on X11, wlroots and
KDE. Next: the package brings `keyrx-apps.desktop` into its two folders; the app
drops its note that nobody knows the program and shows `app_rules_off`; Windows
brings an `Eye` with `Where::Inside`; and a first try on a spare keyboard by the owner.
Decided until the owner says otherwise: no extension for GNOME on Wayland; the protocol of
KDE is used, with its own switch-off.

2026-12-26: a recording goes on when the rules change, and every sentence has a kind.
Next for the app: read `before` and `rules_of` (its texts still say that other rules erase
a recording, `record.restarted`, `record.goesWithTrial`, `bar.recordGoes` and the line "How to
erase it" of the consent), and say `reason` in Japanese.

2026-12-26, later: a rule with `app = "!x"` is off while the program in front is not known.
One place decides it, the engine (`Computer::app` is `None`), so it is the same here, in the
page and on Windows, where nothing tells the program yet. A recording says it with `null`
(format 3; older files are refused), and `why` says "application not known". `app_rules_off`
has no `everywhere` any more. Next for the app: show `app_rules_off`, and drop its note
(`view.appNote`) and the "not working yet" where the program is known.

2026-12-26, evening: work stopped here for a move to another computer. The repair of the key left down
is built and in part measured (see "A key could stay down"). `rebuild/2026-12` with the Windows version is
merged; `keyrx-os-windows` was adapted to `Reason` and `May` and only checked by the compiler. On Windows an app of the
store whose inner window is not found is told as its frame (`next/os-windows/src/windows/eye.rs`, `in_front`);
for `app = "!x"` it should be unknown.
