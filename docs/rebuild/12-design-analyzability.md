# Analysability: rules a machine checks

A person or an AI should be able to repair one part after reading only that part.

## Options

**A. Written rules (today).** `CLAUDE.md` asks for 500 lines per file and 50 per
function; 92 files are longer and a baseline list lets them be. 461 of 1,130 file
paths named in the documents no longer exist. Rules nobody checks rot.

**B. Crate boundaries plus tests that fail (recommended).**

**C. One large crate with module visibility and lint.** Faster to compile from
nothing. Rejected: nothing stops a module from reaching sideways, and the old
daemon (55,659 lines) is what that becomes.

## The allowed arrows

```
             +-- config --+-- lab (CLI)
engine  <----+            +-- web (WASM)
             +-- journal -+-- host (daemon)                        to build
                                 +-- os-linux, os-windows, os-macos

engine, config  <-- migrate --> old keyrx_core, keyrx_compiler     (goes at the end)
```

`next/lab/tests/architecture.rs` holds this table and fails when a crate uses
another that is not listed, when the engine gets a dependency, a clock or an
unordered collection, when a file passes 420 lines, or when a crate drops
`forbid(unsafe_code)`. Only the three `os-*` crates will be allowed `unsafe`
(today: 63 sites, nearly all in `platform/windows` and `uinput_device.rs`).

## Types that prevent mistakes

| Mistake possible today | Prevented by |
|---|---|
| Milliseconds passed as microseconds | one unit, `Micros`; milliseconds exist only in the file format. An alias, not yet its own type: a possible next step |
| Layer 7 used but never defined | layers have names; the parser rejects unreachable and unknown ones |
| Two parsers that disagree | one parser; its writer is its inverse, tested on every converted configuration |
| A decision without a reason | the decision *is* the value that carries `Why` |

## Measured

| | old core + compiler | new engine + config + journal |
|---|---:|---:|
| source lines | 18,770 | 2,960 |
| longest file, lines | over 500 (baseline list) | 415 |
| direct dependencies of the state machine crate | see `01-diagnosis.md` | 0 |

The new side does less in one place: no scripting language. It does more in
another: explanations and masked recordings.
