# The app

Status (2026-12-25): the screens work in a browser with the real engine, and as a
program (Tauri 2) against a pretend service. The shell without its window is tested with
the real service on a pretend computer. **Not tried: the window with the real service, a
real keyboard, an input method, a screen reader, or people.**

```
 screens (React)            Backend            who does the work
 +-------------+   +--------------------+
 | picture     |   | lab.ts   (browser) |-- engine in WebAssembly, files in memory
 | sentence    |---| host.ts  (program) |-- wire.ts -- 8 commands -- src-tauri/core
 | try, "why?" |   +--------------------+               |-- socket of the service
 +-------------+                                        |-- profile folder
        \__ try field: always the engine in the page    `-- editor
```

## Build and look

```sh
cd next/app
pnpm install && pnpm wasm && pnpm build:demo
python3 -m http.server 8942 --bind 127.0.0.1 --directory dist-demo   # static files, any server

pnpm check                       # types, lint, unit tests
pnpm walk                        # the walks below; needs port 8941
```

The program, on a machine without WebKitGTK (from `next/app`):

```sh
pnpm build
docker build -t keyrx-app-build .
run="docker run --rm --init -u $(id -u):$(id -g) -v $(git rev-parse --show-toplevel):/work -v /etc/passwd:/etc/passwd:ro keyrx-app-build"
$run cargo build --release                                # target/app-docker/release/keyrx-app
mkdir -p ../../target/app-run
node tests/shell/service.ts ../../target/app-run 15 &     # pretend service, no keyboard
$run ../tests/shell/look.sh /work/target/app-run ../tests/shell/walk.sh /work/target/app-docker/release/keyrx-app 16
```

## Decisions

| Question | Decision | Why |
|---|---|---|
| Which mockup | A, with B's sentence beside it and B's list | the owner's choice |
| Way out of a field that listens | **Tab and Shift+Tab always leave.** It listens only with the focus and says so. "Tab も試す" lets Tab be tried; then Esc held for 1.5 s leaves | the same way out as from every other control; no trap |
| Cost of that | the Tab key is chosen in the picture or list, not by pressing it | |
| Trial | a banner with the seconds left, no dialog: one has to type to judge it | |
| A trial nobody keeps | old settings back, the change stays on the screen | |
| Keys for the try field | the service rests while a field of the window has the focus; the shell ends that when the window closes | else a remapped key would be remapped twice |
| Scripts | read-only: `Backend.apply` takes an `EditableProfile`, which cannot be made of a script; the store, both backends and the shell each refuse as well | each guard was removed once: a test failed each time |
| Running scripts | browser: a worker with the larger engine, loaded at the first script. Program: a process of its own (`keyrx_profile::apart`) | a script can end what runs it |
| Editable copy | the text comes from `keyrx_profile::editable_copy`, never over an existing file | |
| Port, network | none. Strict CSP, 8 commands and 2 events, one window | |

## Where things are

- `src/words/ja.ts`, `en.ts`: every text. `sentence.ts`: a new kind of action does
  not compile until it has a sentence, and a test compares with the engine's list.
- `src/store/`: the only state. `src/backend/types.ts`: the interface.
- `src-tauri/core`: the shell without a window, tested without WebKitGTK.
  `src-tauri/src/main.rs`: only the window.

The shell puts the text of a trial back when the service refuses it, when nobody
keeps it, when the service goes away, and at the next start if the window died. A
file saved by somebody else meanwhile is left alone.

## Counted, not judged

An action is a click or a key press that steers the program, as in
`03-first-time-user.md`; typing to test is not counted. The numbers are asserted in
`tests/walk/jobs.spec.ts`. The mockups had nothing to apply; here applying and keeping
take 2 of the actions. **These are the shortest ways, walked by a script that knows
them.** The numbers of the other columns are of walkers who did not, so they are not the
same measure. A walk by somebody new is still to be done.

| Job | before | A | B | app, shortest way | characters to read | at 500 a minute |
|---|---:|---:|---:|---:|---:|---:|
| 1. is it working | 5 | ? | ? | 1 | about 60 | 7 s |
| 2. one key | 10 | 3 | 4 | 4 (2 to apply) | about 105 | 13 s |
| 3. tap, hold, H | 20 | 8 | 10 | 8 (2 to apply) | about 240 | 29 s |
| 4. why, and mend it | 16 | 4 | 2 | 0 to see why, 3 to steps, rule and mending | about 170 | 20 s |
| 5. back to the start | 12 | 3 | 7 | 3 (1 to keep) | about 115 | 14 s |

Characters are counted by hand from the texts on the shortest way; 500 a minute is
an assumption.

| Job | Mistakes that are possible | What happens then |
|---|---|---|
| 1 | typing without a field that listens | nothing; both fields say "休み中" |
| 2 | forgetting to apply; not keeping in time | "まだ反映していません"; old settings back, the change stays |
| 3 | pressing H before choosing "while held" | H becomes the key for holding; one undo |
| 4 | taking the offered limit without reading its price | the offer names it; one undo |
| 5 | going back to the start by mistake | a list first, then a trial, then undo |

## Measured

On um690-01, a desktop in use, in the container with software drawing:

| | | command |
|---|---:|---|
| start to window | 101 to 278 ms, median 150, 15 starts | `tests/shell/times.sh` through `look.sh` |
| start to keyboard drawn | 333 to 856 ms, **median 525** | the same |
| an empty page in the same shell, drawn | 474 to 693 ms, 5 starts | the same |
| program | 6.1 MB (3.9 before scripts) | `ls -l target/app-docker/release/keyrx-app` |
| page, gzip | 102 kB code, 216 kB engine, 5 kB style | `pnpm build` |
| engine for scripts, browser only | 2.6 MB, not compressed | `ls -l src/engine-scripts` |

The goal of 500 ms holds for the window. The keyboard was drawn within it in 7 of 15
starts; an empty page needs about as long, so little of it is ours (other work was
running, load 11 on 16 threads). The very first start in a new home folder took more than 4 s, while the system
listed its fonts. Not measured: a real desktop, Windows, macOS, memory.
In the real window these were seen: choosing and trying keys, a trial that nobody keeps with
the file put back, a second window refused, a script with its lines, the editor asked for the
file. Keeping a trial, recording and closing in the usual way were only tested without the window.

Checks: 94 unit tests, 44 walks (28 are axe with 0 violations: 14 moments, light and dark;
one is keys only), 25 tests of the shell (6 with the service of `next/host`). 18 deliberate mistakes: 16 were caught at once; for
one a test was added, the other place moved into the shell and is tested there.
`tests/walk/shots.ts` makes 168 pictures; a selection of each size was looked at.

## Needed from others

1. **Reasons as parts** (`next/journal`). `src/words/reason.ts` cuts the finished text
   with patterns; one changed word there breaks it. Needed: `because` and each step as a
   list of `Text | Key(name) | Rule(id) | Layer { name, on } | Ms`, and the id of the rule on
   each card. Words: ルール for 規則, 割り当て for レイヤー. Then `reason.ts` is deleted.
2. **Service**: ids of rules instead of lines (a loop in a script makes many rules in one
   line: the app shows no link when it is not sure); a request "keys as printed while this
   connection lives" instead of pause and resume, because **a window that crashes while a field listens
   leaves the service paused**; news instead of being asked every second.
3. **`keyrx-config`**: an edit that keeps comments and order. Now writing loses them; the
   list of changes says so before. Mistakes in files are in English only.
4. **`next/lab/tests/architecture.rs`** walks into `next/app/node_modules` and fails on
   somebody else's 427-line file (`flatted`). It should skip folders called `node_modules`.
5. **`scripts/release/build-app.sh`** was not tried with this app.

Not built, as agreed: opposite-hand hold, prior idle, chords, rules per app. Each needs
an `Action` or `Term`, a line in `FORMS` and its texts.
