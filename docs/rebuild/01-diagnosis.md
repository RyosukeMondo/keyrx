# Diagnosis of keyrx 1.1.0 (commit a3c42fec)

Measured 2026-12-24 and 25 on um690-01 (16 threads, other work running). `?` = not
measured.

```
lines of source (tests excluded)
screens   keyrx_ui         72,375  ████████████████████████████████████
daemon    keyrx_daemon     55,659  ████████████████████████████
core      keyrx_core       14,332  ███████
compiler  keyrx_compiler    4,438  ██
documents *.md            143,196  (499 files, 351 of them in .spec-workflow)
```

## Verdict

The core works and is fast. What makes the project hard to continue is the
amount around it: ten times the core's size in screens and services, documents
that no longer match, and decisions the program cannot explain.

## Size and structure

| | Value |
|---|---|
| Largest daemon parts, lines | platform 11,457; web 10,537; daemon 7,172; cli 7,000; config 4,915 |
| Largest UI parts, lines | components 37,131; hooks 9,682; utils 9,052; api 4,180; pages 3,547 |
| Pages, lines | Monitor 494; Devices 404; Config 393 |
| Files over the project's own 500-line limit | 92 (on a baseline list) |
| HTTP routes | 52 |
| Direction of dependencies | daemon -> core; compiler -> core; the screens use core through WASM. No cycle between crates; inside the daemon nothing checks |
| Duplication | two Rhai parsers (core, compiler) with shared builders; the same status over REST, WebSocket, IPC and MCP |
| Unused or silenced code | 96 `allow(dead_code / unused)`; "permissive hold on press" in core's `event.rs` cannot be reached; unused packages: fixedbitset, getrandom (two versions), serde (compiler), rand (daemon) |
| `unsafe` | 63 sites, nearly all in `platform/windows` and `uinput_device.rs` |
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

GitHub CI is switched off, so none of this is noticed.

## Time and size

| | Value |
|---|---|
| Release build, daemon + compiler | 9 min 24 s (4 jobs) |
| WASM build | 1 min 52 s, 2.09 MB |
| Screens build | 2 min 49 s, 11 MB |
| Programs | daemon 23.8 MB, compiler 3.5 MB |
| One key event through the core | 229 ns with the owner's profile, 292 ns with `user_layout` |
| Finger to screen through the daemon | `?` |

## Wrong decisions found in the core

Found by comparing with the new engine, each shown on the old engine alone in
`next/migrate/tests/known_defects.rs`:

1. A tap-hold key keeps the settings it was first used with, also in another layer.
2. A layer stays on when its key means something else at release.
3. A one-shot modifier is forgotten in some orders.
4. Two keyboards due at the same moment are handled in random order.

## Documents against reality

461 of 1,130 file paths named in documents do not exist; 66 of 165 relative links
are broken; README's diagram says version 1.0.0 and its version guide was moved.
The latest GitHub release is v0.1.2 (2026-01-15) although tags reach v1.1.0.
The user guide and the core's documents name no missing path.
