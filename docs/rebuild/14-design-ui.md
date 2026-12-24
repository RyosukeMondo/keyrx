# Screens and their shell

Built since: `26-app.md` has the decisions and our own measurements. This page is the
reasoning before.

## Shell: options

| | A. Tauri 2 (recommended) | B. Daemon + browser (today) | C. Rust only (egui, Slint) |
|---|---|---|---|
| Size | shell program 6.8 MB, **plus** the daemon | nothing beside the daemon (today 23.8 MB, screens inside) | 11.6 / 14.1 MB, plus the daemon |
| Start on macOS, window visible | 163 ms | the browser's, not measured | 168 / 238 ms |
| Start on Linux, first content | 245 ms | not measured | 181 / 196 ms |
| Memory on Linux | 182 MB | the browser's | 47 / 56 MB |
| Screen reader | the system's web view, fine with Narrator | the browser's (our inference) | egui unreliable, Slint good, by the tests cited |
| Japanese input | works, candidate text shown in the wrong place (Windows survey, April 2025) | the browser's (our inference) | egui: Tab and candidate trouble; Slint: broken preview, commit works |
| Tray, updates | built in | own work | extra crates |
| Open port | none (local IPC) | HTTP + WebSocket on localhost: `auth/` (1,004 lines), CORS, DNS rebinding are ours to defend | none |
| Upkeep | web + small Rust shell | web + server | one language, own widgets |

The size, start and memory figures are of small demo programs on other people's
machines (`research-os-and-shell.md`), not ours. Ours, in a container on um690-01: program
6.1 MB, window after 150 ms, keyboard drawn after 525 ms (medians).

**A wins on the open port.** A keyboard tool that listens on HTTP has to defend
itself against every web page. C starts as fast and needs a quarter of the memory; it is
out because the explanation screen is mostly text, tables and editing, which the
web does well, and because of screen readers and Japanese input. The app needs
to run only while somebody uses it, so its memory does not matter much. The daemon stays usable by CLI alone.

The three pages here need no framework (every file under 250 lines). For the
product: TypeScript and React 19. No library of parts was needed: the browser's own
`<dialog>` does what the dialogs need. Start from
the new pages, not from the 36,958 old lines. Svelte 5 would work as well.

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
