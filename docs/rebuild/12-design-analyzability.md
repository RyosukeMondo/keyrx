# Analysability: rules a machine checks

A person or an AI should be able to repair one part after reading only that part.

## Options

**A. Written rules (today).** The one rule with a gate, 500 code lines per file, is
kept without exception. The rules without one are not: 461 of 1,130 file paths
named in the documents no longer exist, one status is served over four
transports, and the daemon's parts use each other freely. What is checked holds;
what is only written rots.

**B. Crate boundaries plus tests that fail (recommended).**

**C. One large crate with module visibility and lint.** Faster to compile from
nothing. Rejected: nothing stops a module from reaching sideways, and the old
daemon (37,431 lines) is what that becomes.

## The allowed arrows

```
             +-- config <-- script
             |      ^          ^
engine  <----+      +- profile +  <--+-- lab (CLI)
             |                       +-- web (WASM, scripts as a feature)
             +-- journal  <----------+-- host (daemon)             to build
                                 +-- os-linux, os-windows, os-macos

engine, config  <-- migrate --> old keyrx_core, keyrx_compiler     (goes at the end)
```

`next/lab/tests/architecture.rs` holds this table and fails when a crate uses
another that is not listed, when the engine gets a dependency, a clock or an
unordered collection, when a crate other than `keyrx-script` uses Rhai or another than `keyrx-profile` knows both forms,
when a file passes 420 lines, or when a crate drops
`forbid(unsafe_code)`. Only the three `os-*` crates will be allowed `unsafe`
(today: 63 sites, 38 of them in `platform/windows` and `uinput_device.rs`).

## Types that prevent mistakes

| Mistake possible today | Prevented by |
|---|---|
| Milliseconds passed as microseconds | one unit, `Micros`; milliseconds exist only in the file format. An alias, not yet its own type: a possible next step |
| Layer 7 used but never defined | layers have names; the parser rejects unreachable and unknown ones |
| Two parsers that disagree | one parser; its writer is its inverse, tested on every converted configuration |
| A decision without a reason | `Decision::Decided` cannot be built without `Why`; that every decision is reported is a test, not a type |

## Measured

| | old core + compiler | new engine + config + journal |
|---|---:|---:|
| product lines | 12,264 | about 3,900 |
| direct dependencies of the state machine crate | 10 | 0 |

Without scripts, which came later (`25-scripts.md`). It does more in one place:
explanations and masked recordings.
