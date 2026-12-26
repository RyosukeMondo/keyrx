<!-- SPDX-License-Identifier: MIT OR AGPL-3.0-or-later -->
# The driver in the test VM

Tried in the test Windows only: `docs/rebuild/27-windows-driver.md`. The driver has a self-made test signature. It loads only with
test signing on and Secure Boot off. Switch that on **only in the test VM, never on a PC in use.**

## On Linux

```
docker build -t keyrx-driver - < ../Dockerfile
build.sh PACKAGES BUILT              needs the three NuGet packages, see build.sh
vm/sign.sh BUILT KEYS OUT            KEYS: a folder outside every repository
```

`OUT` is the folder for the VM: driver, INF, catalog, certificate, these scripts. The key stays in `KEYS`; it is never copied. Neither folder may be inside the other.

## In the VM, PowerShell as administrator

Take a snapshot first. Then, once, by hand, say that this machine is the test VM:

```
(Get-CimInstance Win32_ComputerSystemProduct).UUID | Set-Content C:\keyrx-test-vm.txt
```

Every command refuses, and changes nothing, unless that file names this machine **and** the hardware is that of QEMU, VirtualBox,
VMware or Hyper-V. No script makes the file.

```
powershell -ExecutionPolicy Bypass -File keyrx-vm.ps1 prepare      then restart
... keyrx-vm.ps1 status                                            shows the IDs of the keyboards
... keyrx-vm.ps1 install -Keyboard "HID\VID_...,HID\VID_..."        then plug them in again, or restart
... keyrx-vm.ps1 result -Test 1 -Result pass -Note "..."            writes C:\keyrx-results\results.md
... keyrx-vm.ps1 remove                                            every keyboard works, then the driver goes
... keyrx-vm.ps1 unprepare                                         test signing off; refuses before remove
```

- Each command may be run again at any time, also after one that stopped in the middle.
- `install` refuses the built-in keyboard and the last keyboard without the driver.
- `status`: `Silent` lists marked keyboards whose driver tells no number: they type, but their rules cannot work. Plug them in again first.
  `Doubled` lists keyboards with the name twice; `install` repairs them.
- `remove` takes the name off every keyboard first, unplugged ones too. If one name stays, the driver stays as well: a name
  without a driver is a dead keyboard.
- After `remove`, restart before the next `install`: until then Windows may still be deleting the old driver, and `install` refuses.
- If no keyboard works: the snapshot, or "The way back" in `docs/rebuild/27-windows-driver.md`.
