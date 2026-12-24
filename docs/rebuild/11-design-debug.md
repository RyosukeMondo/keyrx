# Debugging: record, replay, explain

Status: built and running (`next/journal`, `next/lab`, `next/ui-lab/explain`).

## Options

**A. A better log screen.** Print more fields per event. Rejected: today's
Monitor does this and a first-time user had to subtract two timestamps by hand
to learn why a tap was a tap (`03-first-time-user.md`, job 4).

**B. Record input, replay, explain (recommended).** Because the engine is
deterministic, a recording only needs *what was pressed when*. Reasons are
worked out again on demand, so old recordings get better explanations when the
wording improves, and any recording can be run through another configuration.

**C. Record everything the engine did.** Survives engine changes. Rejected as
the main format: larger, and it stores the output text too, which is private.

## What it does now

- One card per key: what came out, why in one sentence, the margin ("38 ms more
  would have made it a hold"), the line of the rule, and the steps.
- `keyrx-lab explain REC --config X`, `keyrx-lab diff REC --config A --new B`
  (exits with 1 if anything changes, so a recording is a regression test). With a
  masked recording the taps and holds are compared, not the hidden keys.
- The screen does the same: edit the configuration, and the rows whose result
  changes are marked at once.

## Privacy: a recording is what somebody typed

| Threat | Rule | State |
|---|---|---|
| Recording without knowing | off at first; a visible sign while on | built in `Recorder`; the sign is a mockup |
| It stays around | memory only, newest N events and newest T seconds, gone on stop | built and tested |
| It leaves the machine | no upload exists; a file is made only by the save button | design rule, to be a test of the daemon |
| The file shows a password | saving hides every key except those that decide something; all hidden keys look the same | built and tested |
| Keys that *must* stay readable are letters (home-row tap-hold) | `telling_keys()` names them; the save dialog must show the list and ask | function built, dialog not |
| A password typed while recording | stop and forget on lock screen and on the pause key; password fields cannot be seen reliably on any OS, so the screen must **not** claim to detect them | not built |
| The privacy rules rot | stages 1 and 3 of `20-roadmap.md` have them as pass conditions | planned |
| Rhythm of typing reveals text | times are kept because they are the reason; offer rounding to 10 ms | not built; residual risk |

The honest sentence for users: "The file does not name the letters you typed,
except the keys you made dual-purpose: F, J. It does contain the rhythm."

## Always-on counters (no private data)

For support without a recording the daemon keeps counts only: tap and hold per
rule, near misses within 30 ms of the limit, watchdog and hook restarts. A near-miss
count is what suggests "raise the limit to 240 ms". Not built.
