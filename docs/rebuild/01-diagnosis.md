# Diagnosis of keyrx 1.1.0 (commit a3c42fec)

"Product" lines leave out test files, test helpers and `#[cfg(test)]` blocks,
counted by a script (approximate). Measured 2026-12-24 and 25 on um690-01 (16 threads, other work running). `?` = not
measured.

```
lines under src/                product   with its tests
screens   keyrx_ui               36,958      72,196   ██████████████████
daemon    keyrx_daemon           37,431      55,659   ███████████████████
core      keyrx_core              8,205      14,332   ████
compiler  keyrx_compiler          4,059       4,438   ██
documents *.md                  143,196  (499 files, 351 in .spec-workflow)
```

## Verdict

The core works and is fast. What makes the project hard to continue is the
amount around it: nine times the core's size in screens and services, documents
that no longer match, and decisions the program cannot explain.

## Size and structure

| | Value |
|---|---|
| Largest daemon parts, product lines | web 8,001; platform 7,296; cli 5,759; daemon 5,233; config 3,499 |
| Largest UI parts, product lines | components 17,570; utils 5,238; hooks 4,728; api 1,880; pages 1,291 |
| Pages, lines | Monitor 494; Devices 404; Config 393 |
| The project's own size gate (500 code lines, tests not counted) | passes, no exceptions. 92 files are longer when tests, comments and blank lines count |
| HTTP routes | 52 |
| Direction of dependencies | daemon -> core; compiler -> core; the screens use core through WASM. No cycle between crates; inside the daemon nothing checks |
| Duplication | two Rhai parsers (core, compiler) with shared builders; the same status over REST, WebSocket, IPC and MCP |
| Unused or silenced code | 96 `allow(dead_code / unused)`; "permissive hold on press" in core's `event.rs` cannot be reached; unused packages: fixedbitset, getrandom (two versions), serde (compiler), rand (daemon) |
| `unsafe` | 63 sites, 38 of them in `platform/windows` and `uinput_device.rs` |
| macOS | no backend exists |
| `core/` folder | only a leftover `Cargo.lock` |

## Dependencies

- Rust: 622 packages. `cargo deny check advisories` fails with 24 advisories,
  among them `rmcp` (DNS rebinding), `rkyv` 0.7, OpenSSL and `bytes`. None was
  examined for whether keyrx can be attacked through it.
- npm: 60+ packages behind (React 18, Vite 7, Vitest 1, Tailwind 3, ESLint 8);
  `npm audit` lists 15 vulnerabilities (9 high, 6 moderate), shipped and
  development packages not separated.

## Tests: state of one full run

| Suite | Result | Time |
|---|---|---|
| core + compiler | 759 of 760 pass | 4.3 s, build 2 min |
| daemon | 1,502 of 1,504 pass, 70 skipped, 4 flaky | 279 s, build 8 min 42 s |
| UI unit | 2,036 of 2,037 pass, 23 skipped | 66 s |
| UI integration | 84 of 88 pass, 13 skipped; 2 more files cannot start | 49 s |
| lint | `clippy -D warnings`: clean, ESLint: clean | |
| not run | Playwright, accessibility and coverage suites; anything on Windows or macOS | |

What fails:

- `compat_fixtures_test::old_krx_files_load...`: its `.krx` fixtures are ignored
  by git, so it fails in every fresh clone.
- `test_api_stress_1000_requests` failed in three tries, and
  `test_dos_resistance_rapid_requests` timed out at 120 s twice. The machine was
  loaded; the cause was not determined.
- 4 tests of `ConfigPage.integration.test.tsx` fail every time, also alone: they
  look for a button named `CapsLock, ...` that the page no longer has.
- `config-editor` and `rpc-communication` need a running daemon.
- One `DevicesPage` test failed in the full run and passed alone: flaky.

The main CI workflow is disabled by its file name and the last runs of the others failed
(2026-11-18), so none of this is noticed.

## Time and size

| | Value |
|---|---|
| Release build, daemon + compiler | 9 min 24 s (4 jobs) |
| WASM build | 1 min 52 s, 2.09 MB |
| Screens build | 2 min 49 s, 11 MB |
| Programs | daemon 23.8 MB, compiler 3.5 MB |
| One key event through the core | 217 ns with the owner's profile, 261 ns with `user_layout`; `process_event` alone 51 ns (project's own benchmark) |
| Finger to screen through the daemon | `?` |

## Wrong decisions found in the core

Found by comparing with the new engine. Each but number 4 is shown on the old
engine alone in `next/migrate/tests/known_defects.rs`; number 4 follows from the
hash map in `Remapper` and has no test:

1. A tap-hold key keeps the settings it was first used with, also in another layer.
2. A layer stays on when its key means something else at release.
3. A one-shot modifier is forgotten in some orders.
4. Two keyboards due at the same moment are handled in random order.
5. Two keys hold the same layer: the first to let go switches it off for both.
6. A key that waited for another tap-hold key is judged by when the wait ended:
   Shift held for 140 ms before X gives a plain X.
7. A hold that types a letter does not use up a one-shot modifier: the next key
   gets it as well.
8. A key that is a one-shot Shift, and a one-shot Ctrl on another layer, only
   ends the Shift there.

Also, a rule for "neither layer A nor layer B" written after one for "not A" is
never used, and nothing says so.

## Documents against reality

461 of 1,130 file paths named in documents do not exist; 66 of 165 relative links
are broken; README's diagram says version 1.0.0 and its version guide was moved.
The latest GitHub release is v0.1.2 (2026-01-15) although tags reach v1.1.0.
The user guide and the core's documents name no missing path.
