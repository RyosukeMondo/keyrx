<!-- SPDX-License-Identifier: MIT OR AGPL-3.0-or-later -->
# Test plan for the VM

Only 0, 1, 3 and parts of 4, 4b, 5c, 10 were run (2026-12-26). Results, the design and how to get a VM: `docs/rebuild/27-windows-driver.md`.

Take a snapshot first. Test 0 comes **before the first load of the driver**. `K1` marked, `K2` not, `K3` same model as `K1`, marked.
Everything is installed and removed with `vm/keyrx-vm.ps1`. After each test look at `status`: `Silent` and `Doubled` must be empty, no crash.

| # | Test | Must be |
|---|---|---|
| 0 | after `prepare`, before `install`: Memory Integrity on (Windows Security, Device security, Core isolation); `verifier /standard /driver keyrxmark.sys wdf01000.sys`; restart. The verifier of KMDF (`VerifierOn`) is switched on by `install` before any keyboard gets the name | `verifier /querysettings` names both drivers; `msinfo32`: virtualization-based security with memory integrity runs. All later tests run like this |
| 1 | type on K1 and K2, probe `watch` | K1 "marked by a driver" 100 %, K2 0 %, value exactly `0x4B58nnnn` |
| 2 | all keys, Pause, PrintScreen, media keys; held keys; German layout with AltGr; Shift + number pad; Japanese layout with 半角/全角, 変換, 無変換 and IME; Filter Keys with repeat | text same as without the driver. For each: marked, unmarked or injected, and the scan code, written down; the table "without a mark" corrected by it |
| 3 | K1 and K3 at once | two numbers, never exchanged; table names both |
| 4 | 1,000,000 presses from a script, both keyboards mixed | count and order equal to what was sent, 0 lost |
| 4a | K1: "Update driver" with the same driver, and "Uninstall device", then plug in | K1 types; name gone; keyrx says so; one repair, mark back |
| 4b | K1 and K3 into other ports, with and without serial | types; with serial marked again or repair offered; without: keyrx asks |
| 4c | upgrade of Windows in place, 25H2 to 26H2 | every keyboard types at sign-in; name kept or repair offered; no name on others |
| 5 | unplug and plug in 200 times while typing, under Verifier | no crash; new number each time; table right within 1 s |
| 5a | `UpperFilters` of K1 with `keyrxmark` twice, plug in again; then `install` once more | `Doubled` names it; events and `Numbers` carry the same number; after `install` once |
| 5b | low resources: `verifier /flags 0x4 /driver keyrxmark.sys wdf01000.sys`, restart, plug K1 in 50 times; then test 0 again | no crash; K2 always types. K1: marked, or `Silent`, or without a mark. If the driver cannot be loaded or the connection fails, K1 is dead: `Problem` in `status`, and it types again after test 0 and plugging in. Never another number |
| 5c | `remove`, then unplug K1, both while a key is held and events come | no crash, K1 types after plugging in |
| 6 | sleep, hibernate, fast start, 20 times | marks after waking |
| 7 | remote desktop, on-screen keyboard, `SendInput` with a forged mark | keyrx reports no mark |
| 8 | delete the `.sys`; remove the test signature; Safe Mode; each also with K2 unplugged | K2 types, also at sign-in; without K2 the on-screen keyboard signs in |
| 9 | delete the package by hand; repair by mouse only; again by the offline registry | K1 types again, each way |
| 10 | `remove`; `install` without a restart; restart; `install`; update | no name left, no empty `UpperFilters` value; `install` refuses while `ServiceLeaving`, and works after the restart; no restart loop; number 1 again and keyrx names the right keyboard |
| 10a | make the spare a mouse with a keyboard collection; unplug the spare, start keyrx | refused as a spare; warning |
| 11 | open the interface of the driver as a normal user | same refusal as for Windows' own keyboard interface |
| 12 | real laptop, not the daily one: Bluetooth, PS/2 built-in, sleep | as 1, 5, 6 |

Parts of 5, 6, 8, 9 and a crash of keyrx run by themselves: `test/vm/faults.sh`. A draft for a real PC (Japanese): `real-pc.ja.md`.
