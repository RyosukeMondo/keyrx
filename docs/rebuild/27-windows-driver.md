# Windows: our own marking driver

> **Only for tests, since 2026-12-25 (document 17).** keyrx uses the numbers of `kbdaddid` on real PCs. This driver shows inside the
> test Windows that a number reaches keyrx; it is not released, not signed for others and gets no new features. The parts on
> distribution and on duties of the later product stay only as knowledge.

State of the facts: 2026-12-25. **C** = confirmed in a primary source, **R** = reported by somebody else, **NF** = not
found, *I* = our inference, **M** = measured here. Continues `24-windows-keyboards.md`, section c.

## Answer

- **Needed:** measured on the owner's PC, Raw Input never came in time (document 24, second run). **Possible:** `next/windows-driver/`
  (driver 351 lines of C) compiles on Linux, Microsoft's InfVerif calls the INF valid. **In the test Windows it works: see "0.1.3.0 in the test Windows".**
- **Only on external keyboards the user chose.** The built-in one is never marked. This makes a lock-out unlikely, not impossible.
- **Windows can take the driver off a keyboard again** (driver update, another USB port). The keyboard then types, its own rules stop,
  keyrx says so and offers one click to repair.
- **Ordinary PCs work without the driver** (decided, document 17): it has only a self-made test signature, which loads with test signing on
  and Secure Boot off. That is switched on in the test VM and nowhere else. Rules for one keyboard are off elsewhere, and keyrx says so.
- **A real signature comes with distribution.** A private person cannot get one; a company of the owner will apply then. Nobody is asked now.
- **Pay nothing before:** the VM tests pass, somebody else has reviewed the code, and the short test of document 24 showed that a stopped key
  gives no Raw Input. If it gave one, no driver were needed.

## 1. Design

```
 keyboard -> kbdhid / i8042prt -> [keyrxmark] -> kbdclass -> Win32 -> hook of keyrx
                                  ExtraInformation = 0x4B58nnnn       dwExtraInfo
                                  number nnnn also on a device interface ---^ table: nnnn = which keyboard
```

### Where

| Fact | |
|---|---|
| Between `kbdclass` and the function driver there may be "one or more optional upper-level keyboard filter drivers" | C [class drivers][cls] |
| Microsoft allows filters "as an upper filter to kbdhid", but: "Avoid using filter drivers unless critical" | C [HID clients][hidc] |
| `kbdclass` sends `IOCTL_INTERNAL_KEYBOARD_CONNECT` down; a filter saves the `CONNECT_DATA` and "substitutes its own" | C [connect][conn] |
| Its callback may "delete, transform, or insert data" and is called from the "ISR dispatch completion routine", so at `DISPATCH_LEVEL` (*I*) | C [callback][cb] |
| A failing filter: "the framework converts the return value to STATUS_SUCCESS, and the I/O manager builds the device stack without the filter driver". **Only for an error in DeviceAdd:** a driver that cannot be loaded, or whose `DriverEntry` fails, leaves the keyboard dead | C [DeviceAdd][add]; dead: R, below |

| How to attach | For | Against |
|---|---|---|
| **Primitive package brings the driver; keyrx sets `UpperFilters` on the chosen keyboards (chosen)** | the others are untouched; an administrator may set it with [`SPDRP_UPPERFILTERS`][setprop] (C); InfVerif `/w` and `/h`: valid (M) | Windows removes the name at every driver installation, a new port has none: next section. If the package is deleted by hand the name stays: that keyboard is dead until repaired |
| Extension INF listing models (`HID\VID_..&PID_..`) with `AddFilter` | Windows keeps it through updates and ports (*I*) | a new signature for each new keyboard model |
| Extension INF for `HID_DEVICE_SYSTEM_KEYBOARD` | | **not available:** "Vendor provided INF must not match on these special hardware IDs" (C [HID IDs][hidid]). InfVerif does not notice (M) |
| `UpperFilters` of the class | usual (Interception, OpenInputBridge); a new port or device update does not lose it (*I*) | **every** keyboard, also at sign-in; InfVerif `/w` refuses it: error 1321 (M). An upgrade once moved such entries to each device (C for [Vista][kb]) |

**Weighed again with the loss of the name: the choice stays.** When it fails, rules stop and the keyboard types. When the class entry
fails, no keyboard types. A loss that is visible and repaired by one click is the smaller evil.

- Kinds of INF today: a "Windows Driver" must pass `infverif /w` ([C][univ]); a signature needs `/h`, whose rules "will become
  stricter" ([C][infh]). A primitive driver has no `[Manufacturer]` and is removed as a whole ([C][prim]).
- USB, Bluetooth, PS/2: same position, same code; only `kbdhid` or `i8042prt` is below. A keyboard with several collections
  appears as several devices ([C][hidc]) and gets several numbers; their container ID is the same.
- Remote desktop, on-screen keyboard, `SendInput`: do not pass a filter on a real keyboard, so no mark (*I*).
- Remove, surprise remove, sleep: the framework handles them. The driver keeps no key, timer or queue of events; sleep does
  not stop its request queue. After a remove the keyboard's driver no longer calls us (*I*; test 5).
- Needs Windows 10 1903 (primitive drivers); built for the older KMDF 1.25 on purpose. A driver for a newer KMDF does not load and kills the keyboard (R [OpenInputBridge][oib]).

### The filter is a state that keyrx keeps true

| Event | The name in `UpperFilters` |
|---|---|
| Driver installed again or updated, by Device Manager or Windows Update | gone: "the registry values UpperFilters and LowerFilters are deleted before the delivery of DIF_INSTALLDEVICE" (C [updating][upd]) |
| Another port, keyboard without serial number | a new device without it (*I*) |
| Upgrade of Windows | NF for Windows 11; for Vista settings "may not be reapplied in exactly the same form" (C [KB 976267][kb]) |

- **Wanted:** the list of chosen keyboards in keyrx's settings. **Real:** the driver's interfaces. The user's keyrx compares them at start and
  whenever a keyboard comes or goes ([`CM_Register_Notification`][notif]; no administrator, *I*). No service, no scheduled task.
- **Difference:** a message, "*Keypad*: Windows removed the marking, its own rules are off. **Repair**". The click asks for administrator
  rights once and starts a small helper. It takes only a device path, checks everything under "No lock-out", sets or removes only our name,
  keeps other names and ends. Then: "unplug the keyboard and plug it in again". Without such rights the rules stay off.
- Same model in another port without serial number: keyrx asks "Is this *Keypad*?" and never decides that alone.

### The mark

`0x4B58` ("KX") in the upper half, a number 1 to 65535 in the lower. `keyrx_mark.h`, `test/mark-vectors.list`.

| Question | Answer |
|---|---|
| Reaches the hook unchanged? | R (document 24); at Microsoft **NF**. First thing to test |
| 32 to 64 bits with a sign? | NF; the top bit is 0, so both give the same value |
| Taken values | pen and touch `0xFF5157xx` for **mouse** messages ([C][pen]). Other tools use the field too; a tag can meet theirs, therefore the three checks below |
| Somebody already wrote a value | a foreign one stays, keyrx sees no mark. One with our tag is replaced: the name stands twice in `UpperFilters`, and the upper copy of the driver writes last, in the event and in the interface |
| Ours? | not `LLKHF_INJECTED`, **and** the tag, **and** the number is in the table |
| Number or hash? | a number counted up: no collisions. The last one is in a volatile registry key, so none returns when the driver is only unloaded. **After an uninstall it starts at 1 again** (the key of the service is deleted, *I*), so keyrx forgets a number when its interface goes: `Marked` in `mark.rs`; two keyboards with one number are none. After 65535 the next keyboard stays unmarked |
| Table | an enabled device interface plus the number on it. The framework enables it "when the device starts" and disables it "when the device stops" ([C][iface]). It is made when the keyboard starts, and only if `kbdclass` was connected and the driver below agreed. A short or second connection is refused, as [Microsoft describes][conn]; a failed one is forgotten, so it may be tried again. So: a number is shown, then every event carries it. That `kbdclass` connects before the start is *I* (its page says only "before it opens the keyboard"); if not, `status` in the VM shows the keyboard as "silent" A plain device property would survive a restart ([C][persist]) and lie |

From number to keyboard: list the interfaces, read the number and `DEVPKEY_Device_InstanceId`, then the parents (VID, PID, serial, port,
container ID), then `keyboard.match`. Same model twice: two paths, two numbers.

**Events without a mark that belong to a marked keyboard.** Windows makes some itself; the driver never sees those (*I*).

| Event | keyrx |
|---|---|
| Left Ctrl before AltGr, scan code `0x21D` (R [AutoHotkey][ahk]; the probe treats it so too) | is no key. With a rule for `RAlt`: stopped, and `RAlt` alone decides; if `RAlt` is sent, Windows adds the Ctrl again (*I*). Without such a rule: passed on |
| Shift up and down around the number pad, `0x22A`, `0x236` (R same) | is no key, passed on |
| Repeat or release without a mark (Filter Keys, NF) | belongs to the press still held, if exactly one keyboard holds that key |
| Japanese keys: 半角/全角, 変換, 無変換, カタカナ | come from the keyboard, so marked (*I*); what the IME sends is injected or has no scan code (*I*) |

**Security.** Any program can put our value in `SendInput`, but the event is then flagged as injected ([C][khs]) and keyrx
ignores the mark. Another kernel driver could forge it; it could do anything anyway. At worst a rule of the wrong keyboard
runs. The driver never reads which key it is, logs only the number, has no control device and takes no request.
New for others: a program that already sees keys can also see from which keyboard. No new way to read keys.

### No lock-out: what is and is not promised

**Not promised:** "nobody is ever locked out". A crash in the kernel hits every keyboard, and a spare that is not plugged in helps nobody.
**Promised:** keyrx marks a keyboard only after another one, unmarked, was seen to type.

- **Built-in keyboards are not offered.** Recognised by: same container ID as the computer, because a device that is not removable inherits
  it ([C][inh]); so also every PS/2 keyboard. The user loses rules that name the built-in keyboard. They write `match` for the external
  one first and `"*"` for the rest; `"*"` then rules the built-in one.
- **"Unmarked and not injected, so it is the built-in one" is a guess** and keyrx does not say it: a third keyboard, remote desktop, a
  keyboard that lost its filter (above) or a foreign value look the same.
- **The spare:** counted by container ID, so one device with several keyboard collections is one. A mouse or headset can also claim to be a
  keyboard; therefore the user types a shown word on the spare, and Raw Input must name that container.
- **At each start** and when a keyboard goes: is an unmarked keyboard that passed this test there? If not, a warning, with "remove the marking".

| Case | On all keyboards (class) | On chosen keyboards |
|---|---|---|
| Driver missing, unsigned, blocked, wrong KMDF; package deleted, name left | no keyboard, also at sign-in (R [OpenInputBridge][oib]) | the chosen one is dead ("Code 39", [C][c39]); the spare types **if it is plugged in** |
| An error inside our `DeviceAdd` | keyboard works, no mark | same |
| A crash in the driver | blue screen, perhaps in a loop | same, but only while that keyboard is plugged in: unplug it |

**The way back,** shown before the installation, to print or photograph:
1. Plug in any other keyboard: a new device has no filter.
2. Mouse only: at sign-in "Accessibility", "On-Screen Keyboard" ([C][osk]); then keyrx "Remove marking", or Device Manager: uninstall the
   keyboard and plug it in again (*I*; test 9).
3. Windows does not start: recovery environment, restore point; or its command prompt: `reg load HKLM\X C:\Windows\System32\config\SYSTEM`,
   take `keyrxmark` out of every `UpperFilters` below `HKLM\X\ControlSet001\Enum\HID` (the number is in `X\Select`, `Current`), `reg unload HKLM\X`.
   That environment has its own registry, so keyboards work there (*I*; test 9). BitLocker asks for the recovery key: have it ready.

- **Install:** check the signature; restore point; package; service exists; then `UpperFilters`; plug in again. "The system prevents
  disable/enabling a keyboard" ([C][hidc]). **Uninstall:** as below.

**What the product must do, not only the VM scripts.** The driver protects only against errors in its own `DeviceAdd`; all else is the installer's:
1. The name last when installing: only after the package is in, the service and its file exist and the signature is one this PC accepts now.
2. The name first when removing: out of **every** device in the registry, unplugged ones too, read back; only then the package. If one stays, the
   package stays. The uninstaller of keyrx does this too, and stops with a message instead of leaving names behind.
3. The name once at each keyboard, never in the class. If it stands twice: repair it.
4. At each start: a name without a service, or a signature Windows no longer accepts, is offered for removal **before** the next restart.
5. The way back above works without any keyboard and is shown before the installation.

### In keyrx, for `next/os-windows`

- `Mark::read(dwExtraInfo)` and `Marked` (the table) are ready and tested in `next/windows-driver/test/mark.rs`.
- **Missing mark, the one rule:** the profile always loads. Rules that name an unmarked keyboard are off, that keyboard gets the `"*"` rules,
  and keyrx shows it as in the message above. Never a guess. Reason: a mark can go at any time, by an update or a pulled plug; refusing
  the profile would then stop every rule. Decided in document 17; where 13 and 24 say "refused", that is right.
- When an interface goes, keys still held on that keyboard are let go.

## 2. The signature

### Now: a test signature, in the test VM only

| Fact | |
|---|---|
| `bcdedit -set TESTSIGNING ON`; Secure Boot must be off, "BitLocker may also affect" it, "Test Mode" on the desktop | C [Microsoft][tests] |
| Never on a PC in use: it then accepts drivers "any certificate can sign" | C same |
| The test certificate must be in the machine's "Trusted Root" store; for installing without a question also in "Trusted Publishers" | C [certificates][tcert] |
| Windows 11 Enterprise 26H2 evaluation, ISO, x64, 90 days, after a registration form. Later the PC "will shut down every hour" | C [Evaluation Center][eval]. Its text speaks of use "on behalf of their organization" |
| The VM is made with Vagrant on another computer of the owner (document 17). It needs two USB keyboards of its own: with QEMU `-device usb-kbd,serial=A` and `serial=B`; other programs: not checked | C [QEMU][qemu], source `hw/usb/bus.c` |

`next/windows-driver/vm/`, how to use it: `README.md` there.

| Part | What |
|---|---|
| `sign.sh`, on Linux without network | makes key and certificate once in a folder outside every repository (it refuses one inside), signs `.sys`, makes and signs the `.cat`, verifies both, puts the folder for the VM together. The key never goes into the VM. Wine cannot make a catalog, so `catalog.py` does: for a real driver package signed by its makers (Virtual Display Driver 26.12.3) its list is byte for byte the same (M) |
| `keyrx-vm.ps1 prepare, status, install, remove, unprepare, result` | refuses unless a marker file names this very machine **and** the hardware is virtual. No script makes the marker |
| Order | a name stands at a keyboard only while the driver can load: last when installing, first when removing. If one name cannot be removed the driver stays |
| `result` | one line per test of `vm-tests.md` with Windows version, crashes, hash of the driver; tests nobody ran are listed as "not run" |

### For the day of distribution

Nothing of this is done or asked before. Prices and rules are of December 2026: look again then.

| Rule | |
|---|---|
| "Beginning in the second half of 2027" production drivers must pass HLK and be signed by WHCP. The quick signature ("attestation") is for tests only, new accounts do not get it "by default" | C [Microsoft, 2026-12-18][dec18], [signing options][offer] |
| Whether we count as "non-PnP" (primitive package, filter at a keyboard): **unclear**, the guide is not published | C same |
| Account: EV certificate of the company, Entra ID administrator, legal contact, questionnaire; D-U-N-S can be skipped | C [register][reg] |
| Certificates last at most 460 days. The signature of a released driver stays valid; an update needs a new certificate | C [CSC-31][csc31]; second part *I* |
| SignPath, Azure Artifact Signing: not for kernel drivers, "Signing with the Partner Center is kernel-mode signing" | C [SignPath][sign], [Azure][art] |
| HLK "Test systems are not supported in a virtual PC": **one** real PC only for tests, wiped; the controller may be a VM under Hyper-V on another PC | C [prerequisites][hlk], [VHLK][vhlk] |
| HLK size: about 20 tests with `Class=Keyboard`; an experienced firm needed 8 weeks (July to September 2026) | R [OpenInputBridge][oib] |
| Tests for "software and filter drivers" rose "from 22 to 41" in February 2026; the text is about file system filters. For us 20 to 41 (*I*) | C [Microsoft][hlk41] |
| HLK needs a CodeQL result | C [CodeQL][cql] |
| Preproduction signature: Secure Boot stays on, but with Microsoft's test keys in the PC; needs the account | C [preproduction][pre] |
| Own kernel signers, for a PC one owns: not Home, 24H2 or later, own Secure Boot keys, "a reset of Windows is required"; no account | C [custom signers][cks] |

| | Certificate, first year | Later years |
|---|---|---|
| Sectigo Japan | 71,500 + token 16,500 JPY = 568 USD | 461 USD |
| GlobalSign | 85,800 + 16,500 JPY = 660 USD | 554 USD |

R [comparison, June 2026][jp], with tax, 1 USD = 155 JPY (assumed). Plus a test PC if none is spare (?). Fee per submission: NF.
Weeks (*I*): D-U-N-S 1 (paid) to 6 (free), EV 1-3, account 1-4 (some wait without an answer, R [Q&A][qa]), HLK 4-8: **7 to 21, plan 20.**
Order: HLK rehearsal with the test signature, if it runs without an account (*I*); questions; certificate; account; HLK; release.

**Questions to Microsoft then (draft, not sent)**
> 1. Our KMDF driver is an upper filter below kbdclass. A primitive driver INF installs it, and our program adds it to the UpperFilters of keyboards the user selects. Is this a PnP or a non-PnP driver under the rules of 18 December 2026, and is this way of installing accepted for WHCP?
> 2. Windows deletes UpperFilters when a device driver is reinstalled. Is there a supported way to keep a filter on one keyboard without listing its model in an INF?
> 3. Which HLK target do we select, a keyboard device or "Software Device", and which tests apply?

> 1. kbdclass の下に入る KMDF の上位フィルターです。プリミティブ ドライバーの INF で導入し、利用者が選んだキーボードの UpperFilters にだけ、当社のプログラムが追加します。2026年12月18日の規則では PnP と非PnP のどちらですか。この導入方法は WHCP で認められますか。
> 2. デバイス ドライバーを入れ直すと UpperFilters は削除されます。INF に機種を書かずに、特定のキーボードのフィルターを維持する正式な方法はありますか。
> 3. HLK ではキーボード デバイスと「Software Device」のどちらを対象に選びますか。必要なテストはどれですか。

### Plan B: UMDF in place of the USB keyboard driver

An ordinary certificate would be enough ([C][pnp]), **but it does not do the job.** `kbdhid` makes the event; a HID driver below it only delivers
reports and cannot write `ExtraInformation` (*I*). It could announce "keyboard 2 sent something", a guess when two type together. A UMDF
*filter* gets requests only at `PASSIVE_LEVEL` and no internal device control ([C][umdf]). **Rejected**; document 24 rated it too well.

## 3. Code

| Check | Result (M, 2026-12-25) |
|---|---|
| `next/windows-driver/check.sh` | 36 mark vectors in C, the same file in Rust; `driver.c` on a pretend Windows with 11 forced failures: pass. It checks setup, order of calls, kinds of objects and contexts, IRQL, open handles and pageable code. 38 deliberate mistakes: 0 missed. Two reviews found 8 and 6 that earlier versions missed; all are in `test/mistakes.sh` |
| `build.sh` in a container, no network: clang-cl 19, WDK and SDK 10.0.28000.3231 from NuGet, `/W4 /WX /kernel /guard:cf` | no warning; `keyrxmark.sys` 22,016 bytes, unsigned. Container: `debian:stable-slim` with clang, clang-tools, lld, llvm; `LLVM=-19` |
| Microsoft's `infverif.exe` in Wine, `/w` and `/h` | valid; three broken or class-wide variants refused by `/w` |
| `clang-cl --analyze` | nothing reported; a planted null pointer is found. It knows no Windows rules such as IRQL. (The clang-tidy run named here before had checked nothing) |
| `build.sh`, then `vm/sign.sh` twice, in the container of `Dockerfile`, no network | no warning; `keyrxmark.sys` 23,960 bytes (0.1.3.0) with the test signature; `osslsigncode` accepts the signature and finds the `.sys` in the catalog. It cannot check the INF against the catalog. A key folder inside a repository, or inside the folder for the VM (or the other way round), is refused: `test/test_sign.sh` |
| `test/test_vm.ps1`, PowerShell 7.4 on a pretend Windows | the commands, each twice; 40 refusals change nothing; 22 mistakes put into `lib.ps1` by hand all caught (two only after the test was improved); the analyzer finds nothing PowerShell 5.1 lacks |
| **Loaded, run; `/analyze`, CodeQL, Driver Verifier, HLK** | **not done**; need Windows |

- **Licence of the WDK:** "install and use any number of copies … to design, develop and test your programs" for Windows; not "publish the
  software for others to copy". So building on Linux is not excluded (*I*), and the packages never go into git.
- **Our licence:** the WDK forbids putting its library code under a licence that demands source; a small part of it is linked into the
  `.sys`. So this folder is `MIT OR AGPL-3.0-or-later` (decided by the owner), text in `LICENSE-MIT`. No legal advice taken.
- The Linux linker leaves odd extra sections. Use its result for checks and the VM; build a release with Microsoft's tools.

**Whose code is it?** Checked 2026-12-25. All files were written here, for this folder. Read before writing: Microsoft's documentation, the
README and decision pages of OpenInputBridge and kbdaddid, posts in the OSR forum, AutoHotkey's list of scan codes and a few lines of its hook (for document text only), a page of the source of Microsoft's framework (MIT). Not opened before or while
writing: any source of `kbfiltr`, kbdaddid or OpenInputBridge. Then a program compared every file with 145 source files (Microsoft's keyboard,
mouse, toaster filter and echo samples; both projects of Applet LLC) and with 1,021 headers of the WDK, for equal runs of 12 words or signs.

| File | Longest equal run, and what it is |
|---|---|
| `driver.c` | 29 signs: "on an error complete the request and return, then set send-and-forget"; else the parameter lists of Microsoft's callbacks |
| `keyrxmark.inf`, `.rc` | 31 and 23: the fixed head of an INF for the class Keyboard; the fixed form of a version resource |
| `test/fake_wdk.h` | against the WDK only `#include` lines. Names, parameters and constants of the interface are Microsoft's, needed to compile; bodies are ours |
| `keyrx_mark.h`, `keyrx_public.h`, `version.h`, tests, vectors, scripts, `ci-job.yaml` | nothing but `#include` lines and lines of a comment frame |

Nothing doubtful was found, no file is left out. `vm/` came later and was compared with the 145 files too. Not compared: the forum posts.
`scripts/release/own-licences.sh` checks the licence line of every file; packages name the second licence in `SOURCE`.

CI job for later: `next/windows-driver/ci-job.yaml`, **not enabled and not tried**.

## Test plan for the VM

`next/windows-driver/vm-tests.md`, 20 tests, **none run yet**. Driver Verifier, KMDF's verifier and Memory Integrity are on before the first load (0).
New after the first review: driver installed again (4a), other port (4b), upgrade in
place (4c), AltGr, number pad, Japanese keys and Filter Keys (2), way back without any keyboard (8, 9), number 1 again (10), false spare (10a);
after the second: the name twice (5a), low resources (5b), removal while typing (5c).

## First load in the test Windows, 2026-12-26

Windows 11 Enterprise evaluation, Japanese, **build 26300.9457**, VM of `vagrant/windows`. **Result: 0.1.2.0 cannot be loaded.** Cause found, repaired
in 0.1.3.0 (next section).

| Step | Seen |
|---|---|
| Test signing | on, certificate in Root and TrustedPublisher. Secure Boot was off already; nothing else was switched off. Snapshot `test-signing` |
| Memory integrity, Driver Verifier | both active before the first load: `SecurityServicesRunning` {1, 2}, `VirtualizationBasedSecurityStatus` 2; `verifier /standard` for `keyrxmark`, `wdf01000`, `kbdclass`, `kbdhid`. Snapshot `guarded`. The VM needs `KEYRX_VM_NESTED=1` for it |
| `install` for `kbd1` only, plugged in again | package accepted; driver not loaded: event 219, 0xC000026C, code 39; `sc start`: error 487. `kbd1` had no driver any more, `status` said `Problem` 39 and `Silent` |
| The same file with memory integrity off | the same error 487, so memory integrity is not the reason |
| Trial files, loaded by hand, memory integrity **off** | lld sets the flag "terminal server aware"; without it the driver starts (3 files, all with the sections merged; no keyboard on it) |
| One trial file, only that flag cleared | **bug check 0x1A** (0x101B, base + 0x8000, .., 0xC0000005) while Windows loaded it. The address is the section `.retplne`, which lld writes without the right to read |

Both are faults of the linking, not of `driver.c`: no line of it had run. `build.sh` now clears the flag and merges those sections;
`test/check_sys.py` refuses a file with either fault (it refuses 0.1.2.0 and the file of the bug check).
Minidump and trial files: `~/.local/share/keyrx-rebuild/driver-build/bugcheck`; snapshot `bugcheck`.

**Raw Input, measured without a driver:** a hook that stops every key of the four keyboards (40 presses): hook 80 events, **Raw Input 0**, window 0. Without
stopping (200 presses): hook 400, Raw Input 400, window 399 (the missing one is not explained). So Raw Input cannot name the keyboard of a key that keyrx stops.

**Not tried:** memory integrity with a driver that loads, marks in the hook, 10,000 keys, plugging, restart, rules for one keyboard, `remove`, all faults, `next/os-windows/vm-tests`.
The tools for the marks are ready: `test/vm/Watch.cs` and `test/vm/many.py`; `many.py check` was only seen to refuse events without marks.
This says nothing about kbdaddid, except that rules for one keyboard need some driver.

## 0.1.3.0 in the test Windows, 2026-12-26

Build 26300.9457, each start from a snapshot. **It loads and works with Memory Integrity and Driver Verifier (standard) on.** No bug check with it
(0 minidumps in all runs). `driver.c` is unchanged since the review. Raw files: `~/.local/share/keyrx-rebuild/driver-build/results-0.1.3.0`.

| Question | Seen |
|---|---|
| One keyboard first | `kbd1` marked, number 1; the 300 events of the other three had no mark |
| 10,000 presses, `ps2`, `kbd1`, `kbd2`, `kbd3` at once | 20,000 of 20,000 events in the hook, in order, each with the number of its keyboard |
| `dwExtraInfo` before the decision | yes: the hook stopped only the keyboard with number 2 (100 of 400 events), decided by the mark |
| Keys that the hook stops | not in Raw Input: 0 of 400; with one keyboard stopped, 300 of 400. Keys let through carry the mark there, too |
| The missing window event of 400 | Windows joins presses of one key that wait in the queue; the message says how many. 19,935 messages, their counts add up to 20,000; 65 stood for more than one |
| Number after plugging in again, or after a restart | **another number**, always the right keyboard. So a number may never be stored, only the path of the keyboard |
| Other port | with a serial number (`kbd1`, port 8): marked. Without (`kbd3`, port 7): a new device, types, no mark; back in its port: marked |
| keyrx, rules for `kbd1` only (`test/vm/rules.sh`) | A = B and CapsLock = Ctrl there; `kbd2`, `kbd3`, `ps2` plain; A on both at once is kept apart; works again after `kbd1` was pulled out and put in |
| `remove` while B was held on `kbd1` and 1,500 presses ran on the others | every event of the others arrived; `kbd1` types after plugging in; no `UpperFilters` value left; `ServiceLeaving` true |
| `install` without a restart | refused with the right text, exit 1 |
| After the restart | no service, no numbers; all four keyboards plain; keyrx says that the 2 rules are off and why |
| `install` again | numbers 1, 2, 3 again |

`ps2` counts as built in, so `install` refuses it; for this test its name was written by hand with `Write-Names`.

## Faults with the driver in, 2026-12-26

`next/windows-driver/test/vm/faults.sh`, 0.1.3.0, build 26300.9457, from the snapshot `reinstalled`, Verifier on, Memory Integrity on (off for hibernation).
After each fault every keyboard has to type "a" into a window.

| Fault | Seen |
|---|---|
| `kbd1` out and in 40 times, its key held, two others typing | 1,722 of 1,722 keys of the others came; all four type; 4 marks, 4 numbers; no crash |
| the worker of keyrx killed while a rule holds B | B is let go, a new worker comes, the rule works again |
| all of keyrx killed at once | every keyboard types as printed. **B stays down until it is pressed once**: nobody is left to let it go |
| hibernation with CapsLock = Ctrl held on `kbd1`, Memory Integrity off | nothing stays down, the marks are there, the rule works on `kbd1` only, no crash |
| Windows starts without test signing, so the driver cannot load | the 3 marked keyboards are dead, also after the sign-in. The unmarked one types; a marked one without a serial number types in another port |
| the way back from there: `remove`, plug in again | all four type, no name left |
| `verifier /query` at the end | `keyrxmark.sys` was watched, nothing found, no minidump |

**Memory Integrity and hibernation do not go together in this VM**: Windows restarts hard in place of it, event 41 with `BugcheckCode=0`. The snapshot `guarded`, without our
driver, does the same, so it says nothing about the driver.

**Not tried:** sleep (this VM has none), hibernation with Memory Integrity, 200 times out and in, a file of the driver that is missing or damaged, the way back by mouse only and by
the offline registry, and the tests of `vm-tests.md` not named here.

**Slow VM.** With Memory Integrity a new PowerShell takes 5 s here. Online, with all processors at 100 %, the watchdog of keyrx ended its worker once as frozen
(loop late by 1.2 s); offline this was not seen again in two runs. Whether only the VM is to blame is not known.

## Progress

- Done: facts, design, driver, tests on Linux, two reviews (the second: "a throw-away VM: yes; a real PC: no", repaired since), licence, test signature and scripts for the VM (tried on Linux only).
- Done in the VM: marks, rules for one keyboard, the faults above. Next, only if it is wanted: the helper and the comparison in `next/os-windows`.
- Weakest points: everything was seen in one VM, never on a real PC; sleep was never tried;
  whether WHCP accepts a filter that a program attaches.

[cls]: https://learn.microsoft.com/en-us/windows-hardware/drivers/hid/keyboard-and-mouse-class-drivers
[hidc]: https://learn.microsoft.com/en-us/windows-hardware/drivers/hid/keyboard-and-mouse-hid-client-drivers
[conn]: https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/kbdmou/ni-kbdmou-ioctl_internal_keyboard_connect
[cb]: https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/kbdmou/nc-kbdmou-pservice_callback_routine
[add]: https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/wdfdriver/nc-wdfdriver-evt_wdf_driver_device_add
[setprop]: https://learn.microsoft.com/en-us/windows/win32/api/setupapi/nf-setupapi-setupdisetdeviceregistrypropertyw
[hidid]: https://learn.microsoft.com/en-us/windows-hardware/drivers/hid/hidclass-hardware-ids-for-top-level-collections
[univ]: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/using-a-universal-inf-file
[infh]: https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/infverif_h
[prim]: https://learn.microsoft.com/en-us/windows-hardware/drivers/develop/creating-a-primitive-driver
[oib]: https://github.com/Applet-LLC/OpenInputBridge
[pen]: https://learn.microsoft.com/en-us/windows/win32/tablet/system-events-and-mouse-messages
[iface]: https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/wdfdevice/nf-wdfdevice-wdfdevicecreatedeviceinterface
[persist]: https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/wdm/nf-wdm-iosetdevicepropertydata
[khs]: https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-kbdllhookstruct
[c39]: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/cm-prob-driver-failed-load
[tests]: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/the-testsigning-boot-configuration-option
[eval]: https://www.microsoft.com/en-us/evalcenter/evaluate-windows-11-enterprise
[qemu]: https://www.qemu.org/docs/master/system/devices/usb.html
[hlk]: https://learn.microsoft.com/en-us/windows-hardware/test/hlk/getstarted/windows-hlk-prerequisites
[vhlk]: https://learn.microsoft.com/en-us/windows-hardware/test/hlk/getstarted/getstarted-vhlk
[dec18]: https://techcommunity.microsoft.com/blog/hardware-dev-center/driver-certification-requirements-are-changing-attestation-signing-for-testing-w/4583417
[offer]: https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/driver-signing-offerings
[reg]: https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/hardware-program-register
[jp]: https://codenote.net/ja/posts/ov-ev-code-signing-certificate-pricing-japan-2026/
[csc31]: https://cabforum.org/2025/11/17/ballot-csc-31-maximum-validity-reduction
[art]: https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart
[sign]: https://signpath.org/terms
[cql]: https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/static-tools-and-codeql
[qa]: https://learn.microsoft.com/en-us/answers/questions/5588206/windows-hardware-developer-program
[pnp]: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/pnp-device-installation-signing-requirements--windows-vista-and-later-
[umdf]: https://learn.microsoft.com/en-us/windows-hardware/drivers/wdf/supporting-kernel-mode-clients-in-umdf-drivers
[upd]: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/updating-driver-files
[kb]: https://mskb.pkisolutions.com/kb/976267
[notif]: https://learn.microsoft.com/en-us/windows/win32/api/cfgmgr32/nf-cfgmgr32-cm_register_notification
[ahk]: https://github.com/AutoHotkey/AutoHotkey/blob/alpha/source/keyboard_mouse.h
[inh]: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/how-container-ids-are-generated-from-the-removable-device-capability
[osk]: https://support.microsoft.com/en-us/windows/use-the-on-screen-keyboard-osk-to-type-ecbb5e08-5b4e-d8c8-f794-81dbf896267a
[pre]: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/preproduction-driver-signing-and-install
[cks]: https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/design/custom-kernel-signers
[hlk41]: https://techcommunity.microsoft.com/blog/windowsdriverdev/hlk-testing-updates-for-software-and-filter-drivers/4495781
[tcert]: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/installing-test-certificates
