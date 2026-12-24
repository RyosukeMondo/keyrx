# Screens and their shell

## Shell: options

| | A. Tauri 2 (recommended) | B. Daemon + browser (today) | C. Rust only (egui, Slint) |
|---|---|---|---|
| Installed size | 6.8 MB on macOS, published | 23.8 MB daemon (measured), UI inside | 11.6 / 14.1 MB, published |
| Window visible | 163 ms on macOS, 245 ms on Linux, published | browser start, not measured | 168 / 238 ms on macOS, published |
| Screen reader | the system's web view | best | egui unreliable, Slint good, by the tests cited |
| Japanese input | works | best | egui and Slint have reported faults |
| Tray, updates | built in | own work | extra crates |
| Open port | none (local IPC) | HTTP + WebSocket on localhost: `auth/` (1,004 lines), CORS, DNS rebinding are ours to defend | none |
| Upkeep | web + small Rust shell | web + server | one language, own widgets |

Published figures come from other people's machines
(`research-os-and-shell.md`), not ours: our own shell must be measured in stage 3.

**A wins on the open port.** A keyboard tool that listens on HTTP has to defend
itself against every web page. C is out because of Japanese input and
accessibility. The daemon stays usable by CLI alone.

Without a framework the three pages here are 85 to 245 lines per file. For the
product: TypeScript with Svelte 5 or React 19; either works. Recommendation:
keep React, because the current screens use it, but start from the new
pages, not from the 72,375 lines.

## Two working mockups

Both run the real engine, so what is tried is what would happen.

- **A, `next/ui-lab/a/`: the keyboard is the screen.** Press or click a key,
  choose beside it, try below it.
- **B, `next/ui-lab/b/`: every rule is a sentence.** Press a key, fill the
  blanks, try under the sentence. The whole configuration is a readable list.

Results of walking the same jobs as `03-first-time-user.md` are in that file.

## Rules for both, from what went wrong before

1. One apply button for the whole configuration, not three per key.
2. The word is "while Space is held", never a layer number.
3. The place that listens to the keyboard is visible and says so.
4. The reason is on the row, not behind it.
5. "Back to the start" exists and lists what it will undo.
