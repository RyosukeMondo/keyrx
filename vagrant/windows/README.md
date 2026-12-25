# The Windows test VM

A throwaway Windows 11 for tests that must never run on a PC in use: the test-signed driver, keyboard hooks, several
keyboards at once. QEMU and Vagrant run in one container; the machine that holds the VM needs only docker and
`/dev/kvm`, no root and no packages.

```
 your PC ── ssh ──> VM host ── container keyrx-winvm ── Vagrant ── QEMU ── Windows
   scripts/windows-vm.sh          127.0.0.1:52222 ───────────────────> sshd (key only)
                                  run/qmp.sock  keyboards, screenshots
                                  run/vnc.sock  the screen
```

## Install, once

1. Get the Japanese ISO of **Windows 11 Enterprise evaluation** from Microsoft's
   [Evaluation Center](https://www.microsoft.com/en-us/evalcenter/evaluate-windows-11-enterprise); the script downloads
   nothing from Microsoft. Expected: `26300.9457…26h2…CLIENTENTERPRISEEVAL…ja-jp.iso`, 8,434,176,000 bytes. Its SHA-256 is
   in the script; we found none published by Microsoft, so it could not be compared. For another ISO: `--sha256 SUM`.
2. Put it on the VM host as `~/.local/share/keyrx-vm/windows.iso`.
3. ```bash
   export KEYRX_VM_HOST=...        # the name of the VM host for ssh; leave it out on that machine itself
   scripts/windows-vm.sh install .local/share/keyrx-vm/windows.iso
   ```

It ends with two snapshots: `clean`, and `test-signing` with test signing on. The answer file accepts Microsoft's terms for the evaluation edition.

## Every day

`scripts/windows-vm.sh` without a word lists the commands.

```bash
scripts/windows-vm.sh up                                  # --offline: Windows reaches nothing, we still reach it
scripts/windows-vm.sh copy probe.exe vm:C:/keyrx-tools/
scripts/windows-vm.sh run --desktop 'C:\keyrx-tools\probe.exe watch --seconds 20' &
scripts/windows-vm.sh keys press kbd1 a b henkan
scripts/windows-vm.sh keys press ps2 a
scripts/windows-vm.sh screenshot /tmp/screen.png
scripts/windows-vm.sh stop
scripts/windows-vm.sh restore clean
```

- `run` is an administrator without a desktop. Hooks and Raw Input need `--desktop` (the signed-in user) or
  `--admin-desktop`.
- To look at and use the screen:
  `ssh -L 5901:$HOME/.local/share/keyrx-vm/run/vnc.sock HOST`, then a VNC viewer on `localhost:5901` (use the home folder
  of the VM host). The keys of the viewer arrive as the PS/2 keyboard.
- Remote desktop (test 7): switch it on in Windows, then add `-L 13389:127.0.0.1:3389` to an ssh connection to the VM.
- Stop the VM when you do not use it. `up` refuses to start when less than 17 GB are available.

## Keyboards

`keys list` shows them: `ps2`, and `kbd1`, `kbd2`, `kbd3` on USB, all of the same model. `kbd1` and `kbd2` have serial
numbers; `kbd3` is another keyboard to Windows in each port. `keys unplug kbd1`, `keys plug kbd1 8` (ports 5 to 8 are free).

QEMU sends an event that names a display only to the keyboard bound to that display, so each USB keyboard has a small
display of its own, in a place on the PCI bus where Windows does not look. Source: `docs/multiseat.txt`, `ui/input.c`
and `hw/usb/dev-hid.c` of QEMU 10.0.

QEMU drops keys when more than 16 events wait in a USB keyboard, and Windows reads one every 8 ms. `KEYRX_KEY_MS` (20) is the
pause after each event. So 1,000,000 presses (test 4) take at least 4.4 hours on one keyboard.

## What is different from a real PC

- Secure Boot off, test signing on, memory integrity impossible (no nested virtualisation), TPM in software. **Only here.**
- The guest reaches the internet, but no private network (`fence.nft`).
- `C:\keyrx-test-vm` marks the machine. A script that installs the driver must refuse to run without it.
- Automatic updates stay on, as the licence says (section 6). So Windows can change between two runs: `up` and `status` show the
  build number and add it with the time to `builds.log` in the state folder. Write it into every test record, and compare two
  runs only with the same number; `restore` brings the older build back until the next update.
- The user `tester` is signed in at the start. Its password is random and stays on the VM host.
- Bluetooth is not there, and whether sleep (test 6) works was not tried.

## The evaluation

90 days from the installation; after that Windows shuts down every hour (Evaluation Center, read 2026-12-25). Going back to
a snapshot does not give more time. Then: `destroy --yes`, and `install` again. `run 'cscript //nologo C:\Windows\System32\slmgr.vbs /dlv'`
shows the time left and how often it may be extended. `status` shows the last day and the days left.

Not used, and why: the box `peru/windows-10-enterprise-x64-eval` of the old Vagrantfile is a Windows 10 of February
2024, built by a private person in a repository that is archived and calls itself outdated. A checksum from the same place
shows only that the download is whole, not what is in the box.

## State of the work (2026-12-25)

**Windows is not installed: the licence text has passages that need a decision first (next section).**

Seen with a small Linux (Alpine 3.25.1) in the same container and the same virtual hardware:

- A key sent to `ps2`, `kbd1`, `kbd2`, `kbd3` arrives from that keyboard only, also with `kbd1` and `kbd2` at the same time.
  変換, 無変換, ¥ and ろ arrive on USB and PS/2. `kbd1` works again after `unplug` and `plug kbd1 8`.
- The small displays of the keyboards are not visible in the guest.
- TPM 2.0 is there; the firmware can do Secure Boot, and it is off (SecureBoot 0, SetupMode 1).
- The guest network reaches the internet and not the router of the home network; the only port is 127.0.0.1:52222.
- `screenshot`, `stop`. Snapshot and restore: with an empty disk only.

Not seen: everything that needs Windows (answer file, ssh, `run`, `copy`, Raw Input, IME, test signing).

## The licence text

Read on 2026-12-25: the English text completely, of the Japanese one the sections 2 and 14.d. In `sources/install.wim` of
the ISO, "Last updated April 2024":

- `Windows\System32\ja-jp\Licenses\Eval\EnterpriseEval\license.rtf` (Japanese)
- `Windows\System32\Licenses\neutral\Eval\EnterpriseEval\license.rtf` (English)

It is the general Windows licence; only section 14.d speaks of evaluation.

| Section | Says |
|---|---|
| 14.d (ii) | "For evaluation (or test or demonstration) use, you may not sell the software, use it in a live operating environment, or use it after the evaluation period" |
| **14.d** | Versions for a limited use: "You may not use such versions of the software for commercial, non-profit, or revenue-generating activities" |
| **2.b, 2.c (v)** | A device is not a system where the software is "installed or accessed solely for remote use over a network"; not "install the software on a server for remote access or use over a network", nor "on a device for use only by remote users" |
| 2.d (v) | remote access is allowed for one licensed user "who physically uses the licensed device", up to 365 days from the last physical use |
| 2.a, 2.d (iv) | one instance on one device, physical or virtual |
| 2.c (iv), 5 | no way round technical limits or activation |
| 6 | automatic updates are part of the agreement; we leave them on |

It says nothing about benchmarks or publishing results, and names no number of days (the Evaluation Center does: 90).

## Files

| | |
|---|---|
| `Dockerfile`, `entry.sh` | the container; it lives as long as Windows runs |
| `Vagrantfile`, `fence.nft` | the machine; what it may reach |
| `keyboards.py` | keyboards and screenshots; test: `python3 vagrant/windows/test_keyboards.py` |
| `autounattend.xml`, `guest-setup.ps1` | the unattended installation |
| `desktop.ps1`, `whichkey.ps1` | run a command on the desktop; say from which keyboard a key came |
| `~/.local/share/keyrx-vm` (VM host) | ISO, disk, snapshots, ssh key; never in git |
