<!-- SPDX-License-Identifier: MIT OR AGPL-3.0-or-later -->
# Test plan for the VM

Not run yet. The design and how to get a VM: `docs/rebuild/27-windows-driver.md`.

Take a snapshot first; Driver Verifier on (standard settings) from test 2 on. `K1` marked, `K2` not, `K3` same model as `K1`, marked.
For test 1 set `UpperFilters` as SYSTEM in the registry of the VM; the installer of keyrx does it later.

| # | Test | Must be |
|---|---|---|
| 1 | type on K1 and K2, probe `watch` | K1 "marked by a driver" 100 %, K2 0 %, value exactly `0x4B58nnnn` |
| 2 | all keys, Pause, PrintScreen, media keys; held keys; German layout with AltGr; Shift + number pad; Japanese layout with 半角/全角, 変換, 無変換 and IME; Filter Keys with repeat | text same as without the driver. For each: marked, unmarked or injected, and the scan code, written down; the table "without a mark" corrected by it |
| 3 | K1 and K3 at once | two numbers, never exchanged; table names both |
| 4 | 1,000,000 presses from a script, both keyboards mixed | count and order equal to what was sent, 0 lost |
| 4a | K1: "Update driver" with the same driver, and "Uninstall device", then plug in | K1 types; name gone; keyrx says so; one repair, mark back |
| 4b | K1 and K3 into other ports, with and without serial | types; with serial marked again or repair offered; without: keyrx asks |
| 4c | upgrade of Windows in place, 25H2 to 26H2 | every keyboard types at sign-in; name kept or repair offered; no name on others |
| 5 | unplug and plug in 200 times while typing | no crash; new number each time; table right within 1 s |
| 6 | sleep, hibernate, fast start, 20 times | marks after waking |
| 7 | remote desktop, on-screen keyboard, `SendInput` with a forged mark | keyrx reports no mark |
| 8 | delete the `.sys`; remove the test signature; Safe Mode; each also with K2 unplugged | K2 types, also at sign-in; without K2 the on-screen keyboard signs in |
| 9 | delete the package by hand; repair by mouse only; again by the offline registry | K1 types again, each way |
| 10 | uninstall; reinstall without a restart; update | no name left, no restart loop; number 1 again and keyrx names the right keyboard |
| 10a | make the spare a mouse with a keyboard collection; unplug the spare, start keyrx | refused as a spare; warning |
| 11 | open the interface of the driver as a normal user | same refusal as for Windows' own keyboard interface |
| 12 | real laptop, not the daily one: Bluetooth, PS/2 built-in, sleep | as 1, 5, 6 |
