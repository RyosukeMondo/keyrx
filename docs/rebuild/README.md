# keyrx rebuild, December 2026

On `main` since 27 December 2026; nothing is released. Where the work stands and what is
next: "State" in `20-roadmap.md`.

## まとめ（日本語）

- 判断の中心（engine）は作り直し、外側は順に置き換えるのがお勧めです。新しい engine
  は、自動で作った約2億9,400万回のキー操作で、今の物と違いが0件でした。
  80万の試行をすべて最後まで比べています。今の物の既知の不具合（8種類）と、わざと
  変えた規則（`22-changed-behaviour.md`）は避けて打っています。
- 「なぜこのキーが出たか」は1画面で分かり、設定を書き替えると、同じ入力の結果がどう
  変わるかもその場で出ます。
- 画面の見本は2案とも、本物の engine で動きます。
- オーナーの3つの決定（TOML と Rhai の両方、A案に B案の文、Windows もキーボードごと）は
  `17-decisions.md` にあります。

## Try it

```sh
next/ui-lab/build.sh          # then open http://127.0.0.1:8931/a/ , /b/ , /explain/
cargo run -p keyrx-migrate -- convert examples/03-vim-navigation.rhai --out new.toml
cargo run -p keyrx-lab -- check new.toml
```

Nothing here takes hold of a keyboard: the pages only see keys typed into them.

## Read

| | |
|---|---|
| `01-diagnosis.md` | the project in numbers |
| `02-alternatives.md` | other tools; where to win, what to stop |
| `03-first-time-user.md` | the same five jobs before and after |
| `10` core, `11` debugging, `12` analysability, `13` OS, `14` screens, `15` configuration | options, rejected ones and why, recommendation |
| `25-scripts.md` | scripts for experts: every function with an example, limits, what is different from before |
| `26-app.md` | the app: how to build and look at it, decisions, numbers, what it needs from others |
| `16-decision-rewrite.md` | rewrite or keep |
| `17-decisions.md` | decisions of the owner, and what follows from them |
| `24-windows-keyboards.md` | how Windows can tell keyboards apart; test for the Dell |
| `27-windows-driver.md` | our own marking driver: design, signing, cost; only built if the measurement asks for it |
| `28-yamy.md` | living beside yamy and moving from it: proposal, and what became of it |
| `29-windows-host.md` | keyrx on Windows without a driver: processes, layers of safety, what cannot work |
| `31-macos-host.md` | keyrx on macOS without a driver: what is used and why, layers of safety, what cannot work, the trial |
| `32-old-findings.md` | 17 defects an outside look found in the old crates, and why none is in the new ones |
| `20-roadmap.md` | state, stages, pass conditions, parallel work |
| `21-linux-host.md` | the Linux service: design, safety tests, numbers, socket for the app |
| `22-changed-behaviour.md` | what the new engine does differently on purpose, its new features, how it was checked |
| `23-release.md` | building the packages for Linux and Windows, checks, what is not verified |
| `research-os-and-shell.md` | sources |

## Checks

```sh
cargo nextest run -p keyrx-engine -p keyrx-config -p keyrx-journal -p keyrx-lab -p keyrx-web -p keyrx-migrate -p keyrx-script -p keyrx-profile
cargo run --release -p keyrx-migrate -- fuzz --configs 40000 --events 4000 --seed 1   # about 2-3 min on 16 threads
for page in a b explain; do node next/ui-lab/$page/walk.test.mjs; done   # server from build.sh running
```
