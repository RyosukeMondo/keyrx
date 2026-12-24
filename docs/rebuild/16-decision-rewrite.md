# Rewrite everything, or keep the core?

| | A. Keep the core, redo the outside | B. New core, old one as judge (recommended) | C. New repository, start over |
|---|---|---|---|
| Core source to understand, product lines | 12,264 | about 2,900, exists | about 2,900 |
| Known core defects | four stay until redesigned | gone; each has a test | gone |
| Proof of same behaviour | none needed | 48 M events, 0 differences; about half of the made-up streams stop early, where the old engine hits a known defect | the same, if the old code is imported |
| Explanations | need a trace through old state | exist | exist |
| Outside left to build | screens, shell, macOS | screens, shell, macOS, host | all of it, and history is lost |
| Main risk | the split state blocks debugging again | two engines live side by side until stage 4 | users of the public repository are left behind |

Recommendation **B**: the usual risk of a rewrite, not knowing what the old one
did, has been measured for the core, up to the first known defect of each stream. It has **not** for the outside: the
OS code holds knowledge that tests do not show (hot-plug, resume, stuck keys, AltGr).

## Fate of the rest

| Part | Lines with tests | Fate |
|---|---:|---|
| `platform/linux`, `emergency`, `held_outputs`, `min_key_down` | about 5,600 | keep the code, move behind the new host trait |
| `platform/windows` | 3,925 | keep the injection and key tables; review the hook on the Dell |
| `web`, `auth`, `ipc`, `services`, `cli`, `config`, `daemon`, `validation` | about 36,400 | replaced by a small host with local IPC and a CLI |
| `keyrx_core`, `keyrx_compiler`, `.krx`, Rhai | 18,770 | deleted once stage 4 passes |
| `keyrx_ui/src` | 72,196 | replaced |
| MCP server (12 tools) | part of `web` | dropped: an AI uses the CLI with `--json`. `keyrx-lab` covers explaining and checking; profiles, devices and status need commands of the new host (stage 1) |
| Documents | 143,196 | archived by tag; the few that are true are rewritten |

Everything stays under AGPL-3.0. Dependencies added so far: `toml_edit`
(MIT/Apache-2.0). No code was taken from other remappers.
