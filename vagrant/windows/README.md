# The Windows test VM

A throwaway Windows 11 for tests that must never run on a PC in use: the test-signed driver, keyboard hooks, several
keyboards at once. QEMU and Vagrant run in one container; the machine that holds the VM needs only docker and
`/dev/kvm`, no root and no packages.

```
 your PC ── ssh ──> VM host ── container keyrx-winvm ── Vagrant ── QEMU ── Windows
   scripts/windows-vm.sh          127.0.0.1:22522 ───────────────────> sshd (key only)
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
   # The password of the Windows user, 16 to 64 letters and digits, comes on standard input. Keep it in a vault.
   (secret get login/keyrx-winvm --field password; echo) |
     scripts/windows-vm.sh install .local/share/keyrx-vm/windows.iso
   ```

It took 22 minutes and ends with the snapshot `clean`, taken when Windows is activated and really shut down. The answer file
accepts Microsoft's licence terms of the evaluation edition, and makes one local user, `tester`; no Microsoft account.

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
- Stop the VM when you do not use it. It gives way to everything else on the machine: CPU weight 4 against 100, 9 GB at most, and
  `up` refuses when less than 13 GB are available. When less than 4 GB are available later, Windows is shut down. If another job
  there will still grow, say by how much: `KEYRX_VM_RESERVE_MB=13000`.
- The tests in `next/os-windows/vm-tests` that lock the screen need the password, without showing it:
  `KEYRX_VM_PASSWORD=$(secret get login/keyrx-winvm --field password) next/os-windows/vm-tests/run.sh`

What tests have to know (learned on 2026-12-26):

- A window that a script starts is behind the others: `keys click X Y` on it first. Else keys go to the program before.
- A key that a test leaves down stays down in Windows after the program that sent it has ended.
- Each `run` opens a connection, 17 s when the machine is busy. `next/os-windows/vm-tests/quick-vm.py` keeps one open.
- `run` with `--admin-desktop` can bring a console of an administrator to the front, where no hook sees a key.

## Keyboards

`keys list` shows them: `ps2`, and `kbd1`, `kbd2`, `kbd3` on USB, all of the same model. `kbd1` and `kbd2` have serial
numbers; `kbd3` is another keyboard to Windows in each port. `keys unplug kbd1`, `keys plug kbd1 8` (ports 5 to 8 are free).

QEMU sends an event that names a display only to the keyboard bound to that display, so each USB keyboard has a small
display of its own, in a place on the PCI bus where Windows does not look. Source: `docs/multiseat.txt`, `ui/input.c`
and `hw/usb/dev-hid.c` of QEMU 10.0.

QEMU drops keys when more than 16 events wait in a USB keyboard, and Windows reads one every 8 ms. `KEYRX_KEY_MS` (20) is the
pause after each event. So 1,000,000 presses (test 4) take at least 4.4 hours on one keyboard.

## What is different from a real PC

- Secure Boot off, TPM in software; memory integrity only with `KEYRX_VM_NESTED=1` at every `up` (seen running on 2026-12-26). **Only here.** Test signing is off;
  `test-signing` switches it on. Take a snapshot first.
- The guest reaches the internet, but no private network (`fence.nft`).
- `C:\keyrx-test-vm` marks the machine. A script that installs the driver must refuse to run without it.
- Automatic updates stay on, as the licence says (section 6). So Windows can change between two runs: `up` and `status` show the
  build number and add it with the time to `builds.log` in the state folder. Write it into every test record, and compare two
  runs only with the same number; `restore` brings the older build back until the next update.
- The user `tester` is signed in at the start. Its password is in the vault and inside the VM, nowhere else.
- Between the first and the second day of use Windows went from 26300.9457 to 26300.10251 by itself, at a shutdown.
- Fast startup is off, so that a shutdown really ends the kernel. Script files are allowed (`RemoteSigned`).
- No Bluetooth. Of the sleep states Windows offers only hibernation (`powercfg /a`); it works, with a key held (`26-hibernate.sh`).

## The evaluation

**Last day: 2027-03-25** (until about 16:38; installed 2026-12-25). `status` shows the days left; after that day `up` refuses.
The owner's conditions, given on 2026-12-25 after reading 14.d, 2.b and 2.c (v): only for tests of keyrx, shown to nobody,
and the time is never made longer: no `slmgr /rearm`, no new installation to get new days, no snapshot for that
purpose. (A restore gives none: measured 129,581 minutes left before one and 129,578 after it, three minutes later.)

**On 2027-03-25, or earlier when the tests are done, delete the VM and the ISO:**

```bash
KEYRX_VM_HOST=... scripts/windows-vm.sh destroy --yes
ssh ... 'rm -r .local/share/keyrx-vm; docker image rm keyrx-winvm; docker network rm keyrx-winvm'
secret rm login/keyrx-winvm
```

Not used, and why: the box `peru/windows-10-enterprise-x64-eval` of the old Vagrantfile is a Windows 10 of February
2024, built by a private person in a repository that is archived and calls itself outdated. A checksum from the same place
shows only that the download is whole, not what is in the box.

## What Windows sends

`privacy.ps1` answers every optional choice with "do not send", as Microsoft's policies, before anybody signs in: diagnostic
data (0, possible only in Enterprise), feedback, advertising id, location, find my device, inking and typing, online speech,
activity history, suggested apps, tailored experiences, error reports, Recall, web search, Defender's cloud and samples.

Still sent, because Windows needs it: activation, Windows Update (with the data of the device that it needs), Defender's
definitions, the time, certificate lists, the check for a network connection. The network was not recorded, so other
traffic of apps (Store, Edge, widgets) is not excluded.

## The ISO

Checked before use, 2026-12-25. HTTPS from `go.microsoft.com`, one redirect to `software-static.download.prss.microsoft.com`.

- Signature, chain to "Microsoft Root Certificate Authority 2010", time stamp and revocation are good (osslsigncode 2.9): `setup.exe`,
  `sources/setup.exe`, `sources/setuphost.exe`, `bootx64.efi`, `bootmgr.efi`; inside `install.wim`: `ntoskrnl.exe`,
  `winload.efi`, `ci.dll`, `lsass.exe`, `explorer.exe`, `kbdclass.sys`, and by catalogue `kbdhid.sys`, `notepad.exe`. A copy of
  `ntoskrnl.exe` with one changed byte is refused.
- `install.wim` has no signature and no integrity table; its own SHA-1 sums fit its content (`wimverify`).
- So these files are Microsoft's and unchanged. It does not prove that for every other file in the ISO.

## State of the work (2026-12-25)

Seen in Windows 11 Enterprise Evaluation 26300.9457:

- Installation without a question; no Microsoft account and no other agreement appeared (a screenshot every 10 seconds).
- `up` (about 1 minute), `stop`, `run`, `run --desktop`, `run --admin-desktop`, exit codes, `copy` both ways, `screenshot`.
- `restore clean`: a file made before it is gone, disk, firmware variables and TPM are those of the snapshot, the TPM is ready.
- `whichkey.ps1`: a key sent to `ps2`, `kbd1`, `kbd2`, `kbd3` comes from that keyboard only; 変換, 無変換, ¥, ろ, カタカナ too.
- Japanese layout (Shift+2 is `"`), and the IME turns `nihongo` into 日本語.
- From inside, the internet answers; the router and the VM host do not. From the home network, port 22522 is closed.
- With a made-up value of 3 GB available, Windows was shut down properly within 21 seconds.

`clean` was made in two steps: after the installation we switched fast startup off and allowed script files by hand, and took it
again. `guest-setup.ps1` does both now, but a new installation with it was not tried.

Seen only with a small Linux in the same virtual hardware: `unplug` and `plug kbd1 8`; keys at the same time. Not seen: test
signing, the driver, remote desktop, hibernation.
`up --offline`, `test-signing` and the driver were seen on 2026-12-26 (document 27).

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
| `autounattend.xml`, `guest-setup.ps1`, `privacy.ps1` | the unattended installation |
| `desktop.ps1`, `whichkey.ps1` | run a command on the desktop; say from which keyboard a key came |
| `~/.local/share/keyrx-vm` (VM host) | ISO, disk, snapshots, ssh key; never in git |
