# Third outside review: open work

State on 2026-12-26: **repaired** (1 to 4 in the code, 5 is `tests/random_desk.rs`, 6 is a text). What is below is how it was. The reviewed commit is 2413f77b. Verdict: the owner can try it on a daily PC without a driver, once finding 1 is
repaired. The reviewer's cases are here as text, so that the test run stays green:

```bash
git apply next/os-windows/review3/fake.patch      # the pretend Windows gets `foreign` and `layout`
for f in reviewer reviewer_random reviewer_pad; do cp next/os-windows/review3/$f.rs.txt next/os-windows/tests/$f.rs; done
cargo test --release -p keyrx-os-windows --test reviewer_random   # today: q2 q5 q6 q7 q8 q9 fail
```

q2 fails only because Space (tap or hold) holds CapsLock back for a moment: a fault of the case, not of keyrx (read, not run without Space). Its output today: `output-*.txt`.

| | Finding | Where |
|---|---|---|
| 1 **blocking** | NumLock on, a tap-or-hold key that gives Shift, a key of the number pad: Shift is down for ever. Windows presses Shift again without the made-up mark, and `gate.rs` takes it for a hand | `gate.rs` `see`, `made_up`; `sent.rs` `to_lift` |
| 2 | Ctrl from CapsLock outlives the promise: (a) another program sends a CapsLock release, (b) the layout goes from US to Japanese while it is held | `caps.rs` `saw`, `front.rs` `see` |
| 3 | AltGr held over a resume or the lock screen leaves LCtrl down | `gate.rs` `made_up` |
| 4 | Keys typed while the keyboard is given back overtake the unread ones; unread keys are dropped when the lock or an administrator window comes | `os.rs` `let_go`, `keyboards_changed`; `host/src/remap/give_back.rs` |
| 5 **most important** | `tests/random_keyboards.rs` knows no real Ctrl/Alt, NumLock, lock, pause, layout change, other programs. Without `breaks_off` in `front.rs` it still passes. q9 (a real RShift stays down) is not traced | tests |
| 6 | Any remapped key that is held last repeats as printed on the lock screen (Space held as Ctrl types spaces into the password field). Say it in status, in document 29, and give the app the text | `os.rs` `notes` |

Notes of the reviewer: log rounds of the loop over 5 ms with the step that took it, move the look at the window (`os.rs` `look_around`, 4 times a second) off the key loop, then
repeat VM test 23 (one key took 49 ms); `eye.rs` `inside` can wait 1 s for a program of the Store; VM tests 22 and 26 print what they should require;
`quick-vm.py` starts its server with `KEYRX_VM_PASSWORD` in the environment.

## A design, thought through but not written or tried

- **Test first**: one random test with all disturbances together and the property "no hand on a key: nothing of ours down, and A types a plain a". What real Windows does is not known
  for 1, so let the pretend Windows choose at random whether the Shift that comes back is marked, and whether it is injected.
- **1**: ask for the facts at each send (Shift down for programs, NumLock) instead of remembering them. If both are on, send Shift up, the arrow by number, Shift down in one
  batch; then Windows makes nothing up for keys of ours. In the gate, remember for each Shift the verdict of its made-up release; the next press of that Shift is Windows giving
  it back: same verdict, no stroke. Forget it at an ordinary release. After the batch, if a Shift that is not ours went up meanwhile, release it again.
  NumLock: `GetKeyState` is stale in an old thread that reads no messages, see `examples/trial.rs` `watch`.
- **2**: after every event that can cost the promise, also injected ones of others, ask again; without an answer `gate.end`. The CapsLock release that keyrx itself sends by number does
  not cost it. A layout change is only seen later (`GetKeyboardLayout` of the thread in front), and the release may be missed already, and asking would then bring a false promise: so
  end the press at once if the old or the new layout is Japanese.
- **3**: the made-up Ctrl follows the open press of RAlt: its verdict at the release, "would it be stopped" at the press; without an open press a release passes.
- **4**: `Os::let_go` returns `Option`: `Some(keys)` while it still holds the keyboard, `None` when it is given back. The host types, releases, and asks again until `None`. Linux gives everything in
  the first answer. At a lost sight hand out the unread strokes before `Unplugged`.

## VM tests to add

Number pad with a Shift made by a rule, then Space+A, **and before that the raw events of Windows around it** (`trial --raw`), which settle finding 1; CapsLock held over a layout change both ways and
over a CapsLock release of another program; the shortcut of Sticky Keys on, CapsLock held for 10 s with several presses of Ctrl, no question may appear (keyrx sends a Shift each time);
German layout with CapsLock = Ctrl and AltGr, also over a resume; test 24 with changing letters, and their order.

## Traps

- Never edit a script in `vm-tests` while a run uses it: bash reads it bit by bit. Run from a copy of the folder.
- `need` in `lib.sh` has a local variable `before`; a condition with a variable of that name of your own compares the wrong one.
- `cargo test --workspace` would run the tests of the old `keyrx_daemon`, which touch real keyboards. Exclude `keyrx_daemon`, `keyrx_core` and `keyrx_compiler`.
- A test that stops early after hibernation leaves the screen locked, and every later test says "window in front: ". Restart Windows then.
- `up` right after `stop` fails once now and then; call it again.
