# Windows: our own marking driver

State of the facts: 2026-12-25. **C** = confirmed in a primary source, **R** = reported by somebody else, **NF** = not
found, *I* = our inference, **M** = measured here. Continues `24-windows-keyboards.md`, section c.

## Answer

- **Possible.** Code: `next/windows-driver/` (driver 247 lines of C). It compiles on Linux, Microsoft's InfVerif calls
  the INF valid. **It was never signed, installed, loaded or run.**
- **Only on keyboards the user chose, never on all.** One keyboard always stays without it, so nobody is locked out.
- **Signing is the open part, not the code.** Path 1 below: about 570 USD in the first year, 460 later, 3 to 4 months, two
  real PCs. No source says that Microsoft accepts a sole proprietor. Ask before paying.
- **Pay nothing before:** the probe of document 24 says a driver is needed; the VM test passes; Microsoft and the CA said yes.
- Register **before July 2027**: later accounts do not get the quick signature ("attestation") by default.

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
| A failing filter: "the framework converts the return value to STATUS_SUCCESS, and the I/O manager builds the device stack without the filter driver" | C [DeviceAdd][add] |

| How to attach | For | Against |
|---|---|---|
| **Primitive package brings the driver; keyrx sets `UpperFilters` on the chosen keyboards (chosen)** | the others are untouched; an administrator may set it with [`SPDRP_UPPERFILTERS`][setprop] (C); InfVerif `/w` and `/h`: valid (M) | the name stays if somebody deletes the package by hand: that keyboard is dead until repaired |
| Extension INF with `AddFilter`, for the ID `HID_DEVICE_SYSTEM_KEYBOARD` | Windows adds and removes it alone; new keyboards too | "Vendor provided INF must not match on these special hardware IDs" (C [HID IDs][hidid]), though InfVerif accepts it (M). All HID keyboards at once. **Second choice, if Microsoft agrees** |
| Extension INF listing models (`HID\VID_..&PID_..`) | allowed, clean | a new signature for each new keyboard model |
| `UpperFilters` of the class | usual (Interception, OpenInputBridge) | **every** keyboard, also at sign-in; InfVerif `/w` refuses it: error 1321 (M) |

- Kinds of INF today: a "Windows Driver" must pass `infverif /w` ([C][univ]); a signature needs `/h`, whose rules "will become
  stricter" ([C][infh]). A primitive driver has no `[Manufacturer]` and is removed as a whole ([C][prim]).
- USB, Bluetooth, PS/2: same position, same code; only `kbdhid` or `i8042prt` is below. A keyboard with several collections
  appears as several devices ([C][hidc]) and gets several numbers; their container ID is the same.
- Remote desktop, on-screen keyboard, `SendInput`: do not pass a filter on a real keyboard, so no mark (*I*).
- Remove, surprise remove, sleep: the framework handles them. The driver keeps no key, timer or queue of events; its request queue
  is not stopped by sleep. After a remove the keyboard's driver no longer calls us (*I*; test 5).
- Needs Windows 10 1903 (primitive drivers); built for the older KMDF 1.25 on purpose. A driver for a newer KMDF does not load and kills the keyboard (R [OpenInputBridge][oib]).

### The mark

`0x4B58` ("KX") in the upper half, a number 1 to 65535 in the lower. `keyrx_mark.h`, `test/mark-vectors.list`.

| Question | Answer |
|---|---|
| Reaches the hook unchanged? | R (document 24); at Microsoft **NF**. First thing to test |
| 32 to 64 bits with a sign? | NF; the top bit is 0, so both give the same value |
| Taken values | pen and touch `0xFF5157xx` for **mouse** messages ([C][pen]). Other tools use the field too; a tag can meet theirs, therefore the three checks below |
| Somebody already wrote a value | it stays. keyrx sees no mark |
| Ours? | not `LLKHF_INJECTED`, **and** the tag, **and** the number is in the table |
| Number or hash? | a number counted up: no collisions. The last one is in a volatile registry key, so none returns before Windows restarts, even if the driver was unloaded. After 65535 the next keyboard stays unmarked |
| Table | an enabled device interface plus the number on it. The framework enables it "when the device starts" and disables it "when the device stops" ([C][iface]). A plain device property would survive a restart ([C][persist]) and lie |

From number to keyboard, in keyrx: list the interfaces (`CM_Get_Device_Interface_List`), read the number and
`DEVPKEY_Device_InstanceId`, then the parents (VID, PID, serial, port, container ID), then `keyboard.match`.
Same model twice: two instance paths, two numbers. Without a serial number the container ID may be "randomly generated"
([C][cont]) and the path follows the port (*I*): say so in the app and let the user name the keyboard again.

**Security.** Any program can put our value in `SendInput`, but the event is then flagged as injected ([C][khs]) and keyrx
ignores the mark. Another kernel driver could forge it; it could do anything anyway. At worst a rule of the wrong keyboard
runs. The driver never reads which key it is, logs only the number, has no control device and takes no request.
New for others: a program that already sees keys can also see from which keyboard. No new way to read keys.

### No lock-out

Two keyboards are needed for a rule per keyboard to make sense. So the installer **always leaves one keyboard without the
driver** (the built-in one, or the one the user points at). Its rules are the general ones.

| Case | On all keyboards (class) | On chosen keyboards |
|---|---|---|
| Driver missing, unsigned, blocked, wrong KMDF | no keyboard, also at sign-in | the chosen one is dead ("Code 39", [C][c39]); the other types |
| An error inside our `DeviceAdd` | keyboard works, no mark | same |
| Package deleted, name left | no keyboard after a restart (R [OpenInputBridge][oib]) | the chosen one only |
| Safe Mode | may not help (R, document 24) | one keyboard is free of us; the other NF |
| A crash in the driver | blue screen, perhaps in a loop | same, but only while that USB keyboard is plugged in: unplug it |

- **Install:** check the signature; restore point; install the package; see that the service exists; set `UpperFilters` on the chosen
  keyboards, keeping other names; ask to plug them in again. "The system prevents disable/enabling a keyboard" ([C][hidc]).
- **Uninstall:** first our name out of every keyboard, unplugged ones too, then the package. keyrx checks at each start for a
  name without a service and offers to remove it.
- **By hand, with a mouse:** Device Manager, uninstall the keyboard, plug it in again. The new entry should have no filter (*I*; test 9).
- **Rule:** driver absent, or its name absent, means the keyboard works as before.

### In keyrx, for `next/os-windows`

- `mark: Option<Mark>` on an input event; `Mark::read(dwExtraInfo)` is ready and tested in `next/windows-driver/test/mark.rs`.
- `None`, or a number not in the table after one fresh look: only the rules for all keyboards apply.
- A profile with a rule for a keyboard that is not marked is refused at load: "Rules for *Keypad* need the keyrx keyboard driver,
  which is not active on it. All other rules work." Never a guess, not even "it must be the other one".

## 2. A signed driver

### Test signature and test machine

| Fact | |
|---|---|
| `bcdedit -set TESTSIGNING ON`; Secure Boot must be off, "BitLocker may also affect" it, "Test Mode" on the desktop | C [Microsoft][tests] |
| Only in a VM. Never on a daily PC: it accepts drivers "any certificate can sign" | C same |
| Windows 11 Enterprise 26H2 evaluation, ISO, x64, 90 days, after a registration form. Later the PC "will shut down every hour" | C [Evaluation Center][eval]. Its text speaks of use "on behalf of their organization" |
| On KVM: `-device usb-kbd,serial=A` and `serial=B`, or without serial for "same model, no serial"; a real one with `usb-host` | C [QEMU][qemu], source `hw/usb/bus.c` |
| Two emulated keyboards: each takes a `display`, to steer which one gets the keys | *I* from `dev-hid.c`; not tried |
| QEMU is not installed on this machine (a container could hold it) | M |
| Debugger by network (KDNET) needs WinDbg on a second Windows | C [KDNET][kdnet] |
| **HLK: "Test systems are not supported in a virtual PC or any third-party Hypervisor environment"** | C [prerequisites][hlk]. Only the controller may be a VM ([VHLK][vhlk]) |

### Rules for a real signature

| Fact | |
|---|---|
| "Beginning in the second half of 2027" production drivers must pass HLK and be signed by WHCP | C [Microsoft, 2026-12-18][dec18] |
| From then attestation "won't be enabled for new accounts by default"; installed drivers are not revoked; how normal PCs treat attested drivers later is open | C same |
| Non-PnP drivers have until the first half of 2028; the guide on what counts as non-PnP is not published. **Our kind: unclear** | C same |
| Already today attestation is "for testing purposes only" | C [signing options][offer] |
| Since April 2026 old cross-signed drivers are not trusted by default; the text names only WHCP and a list | C [driver policy][wdp]. A public question whether attested ones count: no answer found. R: no difference seen ([OpenInputBridge][oib]) |
| Account: EV certificate, Entra ID administrator, legal contact, questionnaire. D-U-N-S can be skipped ("I don't have D-U-N-S number") | C [register][reg]. Only "organization" and "company" are named; **sole proprietor: NF** |
| EV for a sole proprietor exists in the rules; needs a government registration and a face-to-face check by a notary, lawyer or accountant | C [CA/B Forum][csbr] |
| SSL.com sells it: "No business entity required", and names Partner Center access as a use; yet applicants "must appear in a qualified independent business listing" such as Dun & Bradstreet | C [product][solep], [guide][soleg]; it is a seller's promise, not Microsoft's |
| In Japan Sectigo Japan takes sole proprietors with 開業届 | R [comparison, June 2026][jp] |
| D-U-N-S from Tokyo Shoko Research: free in about 6 weeks, paid in about 1 | R same |
| Certificates last at most 460 days since 2026-03-01 | C [CSC-31][csc31] |
| Azure Artifact Signing: organisations in Japan yes, individuals only USA and Canada; no EV; not for drivers | C [quickstart][art]; drivers: C "Signing with the Partner Center is kernel-mode signing" |
| SignPath: free for open source, and it does sign a **user-mode** driver | C [terms][sign], [Virtual Display Driver][vdd]. A kernel driver: no, only Microsoft can |
| HLK size: about 20 tests with `Class=Keyboard`, 69 with `System`; a Japanese firm got both signatures in 8 weeks | R [OpenInputBridge][oib], document 24. An older report: only 2 as "Software Device" (R [OSR 2020][osr]) |
| HLK needs a CodeQL result; SDV is "no longer supported" | C [CodeQL][cql], [SDV][sdv] |
| Fee per submission | NF today |

### Paths for one person in Japan

1 USD = 155 JPY (assumed). Prices from [the June 2026 comparison][jp] (with tax) or the seller's page. Weeks are estimates (*I*).

| | **1. Own account, HLK (recommended)** | 2. A firm signs for us | 3. No signature |
|---|---|---|---|
| Steps | D-U-N-S; EV; Entra tenant; account; HLK on real PCs; submit | find one; it reviews, tests and submits under its name | keyrx without rules per keyboard on Windows; driver only as source |
| Papers | ID, 開業届, D-U-N-S, phone in a listing, English form with notary | a contract | none |
| First year | Sectigo Japan EV 71,500 + token 16,500 JPY = **568 USD**. GlobalSign 85,800 + 16,500 = 660 (sole proprietor NF). SSL.com 359 + key storage: own HSM 75 plus its rent, or its cloud 100 a month | 0 to ? | 0 |
| Later years | **461 USD** (GlobalSign 554) | 0 to ? | 0 |
| Also | two PCs only for tests (0 if spare; else ?), notary ? | | an adapter in hardware for those who need it (document 24) |
| Weeks | 12 to 16: D-U-N-S 1-6, EV 1-3, account ? (some wait without an answer, R [Q&A][qa]), HLK 2-4 | ? | 0 |
| Can fail | Microsoft wants a company; the CA refuses; an HLK test does not fit a filter; the certificate must be bought again **every** year to send an update | nobody wants the risk; every update waits for them | |

Steps of path 1, each a gate: (a) probe on the Dell, 0 USD; (b) VM test, 0 USD; (c) the questions below; (d) D-U-N-S; (e) EV;
(f) account, **by May 2027 at the latest**; (g) attested build for a few testers; (h) HLK, then release for everybody.
Signed versions stay valid without a certificate, so the driver should change almost never.
If Microsoft wants a company, a 合同会社 opens the way but costs much more than the certificate; not compared here.

### Plan B again: UMDF in place of the USB keyboard driver

Cheaper to sign today: on x64 an ordinary certificate on the catalog is enough ([C][pnp]), perhaps free by SignPath; the driver policy
covers kernel drivers only ([C][wdp]). **But it does not do the job.** `kbdhid` makes the event; a HID driver below it only delivers
reports and cannot write `ExtraInformation` (*I*). It could tell keyrx "keyboard 2 just sent something" before the key comes; when
two keyboards type together that is a guess. And it answers for the whole keyboard, one entry per model, USB only.
A UMDF *filter* below `kbdhid` is no way out: requests must come at `PASSIVE_LEVEL` and never as internal device
control ([C][umdf]), which the USB side uses (*I*). **Rejected as a replacement**; document 24 rated it too well.
Only what Windows brings: event tracing of USB would show the keys themselves and needs an administrator (*I*, rejected). Nothing else found.

### Questions only they can answer (drafts, not sent)

**Microsoft, Partner Center hardware support**
> 1. I am a sole proprietor in Japan without a company. Can I join the Windows Hardware Developer Program with an EV certificate issued to a sole proprietor?
> 2. My KMDF driver is an upper filter below kbdclass. It is installed by a primitive driver INF, and my program adds it to the UpperFilters of keyboards the user selects. Is this a PnP or a non-PnP driver under the rules of 18 December 2026, and is this way of installing accepted for WHCP?
> 3. May an extension INF with AddFilter match HID_DEVICE_SYSTEM_KEYBOARD for this purpose?
> 4. Will attestation-signed drivers load on retail Windows 11 with the Windows Driver Policy enforced, now and after mid-2027?
> 5. Which HLK tests apply, and may the test system be a virtual machine?

> 1. 日本の個人事業主で、法人はありません。個人事業主名義のEV証明書で Windows Hardware Developer Program に登録できますか。
> 2. kbdclass の下に入る KMDF の上位フィルターです。プリミティブ ドライバーの INF で導入し、利用者が選んだキーボードの UpperFilters にだけ、当方のプログラムが追加します。2026年12月18日の新しい規則では PnP と非PnP のどちらですか。この導入方法は WHCP で認められますか。
> 3. この目的で、AddFilter を使う拡張 INF を HID_DEVICE_SYSTEM_KEYBOARD に一致させてもよいですか。
> 4. 構成証明署名のドライバーは、Windows Driver Policy が有効な一般の Windows 11 で、現在と2027年後半以降に読み込まれますか。
> 5. どの HLK テストが必要ですか。テスト機は仮想マシンでもよいですか。

**CA (Sectigo Japan, GlobalSign, SSL.com)**
> Do you issue an EV code signing certificate to a sole proprietor in Japan without a registered company, for the Microsoft hardware program? Which papers do you need (開業届, trade name registration, D-U-N-S, notary), which name appears in it, is the token sent to Japan, and what is the full price for the first and the second year?

> 法人登記のない日本の個人事業主に、Microsoft のハードウェア プログラム登録用のEVコードサイニング証明書を発行できますか。必要書類（開業届、商号登記、D-U-N-S、公証など）、証明書に載る名義、トークンの日本への発送、初年度と2年目の総額を教えてください。

## 3. Code

| Check | Result (M, 2026-12-25) |
|---|---|
| `next/windows-driver/check.sh` | 31 mark vectors in C, the same file in Rust, `driver.c` on a pretend Windows with 11 forced failures: pass. 16 deliberate mistakes put in: all caught (one only after the test was improved) |
| `build.sh` in a container, no network: clang-cl 19, WDK and SDK 10.0.28000.3231 from NuGet, `/W4 /WX /kernel /guard:cf` | no warning; `keyrxmark.sys` 21,504 bytes, unsigned. Container: `debian:stable-slim` with clang, clang-tools, clang-tidy, lld, llvm, wine |
| Microsoft's `infverif.exe` in Wine, `/w` and `/h` | valid; three broken or class-wide variants refused by `/w` |
| clang-tidy with the clang analyzer | nothing reported (a planted null pointer was found). It knows no Windows rules such as IRQL |
| **Loaded, run, signed; `/analyze`, CodeQL, Driver Verifier, HLK** | **not done**; need Windows |

- **Licence of the WDK:** "install and use any number of copies … to design, develop and test your programs" for Windows; not "publish the
  software for others to copy". So building on Linux is not excluded (*I*), and the packages never go into git.
- **Open:** the WDK forbids putting its library code under a licence that demands source; a small part of it is linked into the `.sys`, and
  ours is AGPL. The simple way out is a second, permissive licence (MIT) for this folder. No legal advice taken; **the owner decides.**
- The Linux linker leaves odd extra sections. Use its result for checks and the VM; build a release with Microsoft's tools.
- Written from Microsoft's documentation and this design. The code of the sample `kbfiltr` (its repository: MS-PL) was not opened.

CI job for later, text only, **not enabled and not tried**:

```yaml
driver:
  runs-on: windows-2025
  steps:
    - uses: actions/checkout@v4
    - run: nuget install Microsoft.Windows.WDK.x64 -Version 10.0.28000.3231 -OutputDirectory pkg -ExcludeVersion
    - shell: cmd
      run: |
        for /f "delims=" %%i in ('"%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe" -latest -property installationPath') do call "%%i\VC\Auxiliary\Build\vcvars64.bat"
        set W=%CD%\pkg\Microsoft.Windows.WDK.x64\c
        set S=%CD%\pkg\Microsoft.Windows.SDK.CPP\c
        set K=10.0.28000.0
        cd next\windows-driver
        cl /nologo /c /W4 /WX /O2 /GS /guard:cf /kernel /Zl /analyze /analyze:plugin EspXEngine.dll /D_AMD64_ /D_WIN64 /DAMD64 /D_WIN32_WINNT=0x0A00 /DNTDDI_VERSION=0x0A000005 /DKMDF_VERSION_MAJOR=1 /DKMDF_VERSION_MINOR=25 /I"%W%\Include\%K%\km" /I"%W%\Include\wdf\kmdf\1.25" /I"%S%\Include\%K%\shared" /I"%W%\Include\%K%\km\crt" driver.c
        "%W%\tools\%K%\x64\infverif.exe" /v /w keyrxmark.inf
```

## Test plan for the VM

Take a snapshot first; Driver Verifier on (standard settings) from test 2 on. `K1` marked, `K2` not, `K3` same model as `K1`, marked.
For test 1 set `UpperFilters` as SYSTEM in the registry of the VM; the installer of keyrx does it later.

| # | Test | Must be |
|---|---|---|
| 1 | type on K1 and K2, probe `watch` | K1 "marked by a driver" 100 %, K2 0 %, value exactly `0x4B58nnnn` |
| 2 | all keys, held keys, Pause, PrintScreen, media keys | same as without the driver |
| 3 | K1 and K3 at once | two numbers, never exchanged; table names both |
| 4 | 1,000,000 presses from a script, both keyboards mixed | count and order equal to what was sent, 0 lost |
| 5 | unplug and plug in 200 times while typing | no crash; new number each time; table right within 1 s |
| 6 | sleep, hibernate, fast start, 20 times | marks after waking |
| 7 | remote desktop, on-screen keyboard, `SendInput` with a forged mark | keyrx reports no mark |
| 8 | delete the `.sys`; remove the test signature; Safe Mode | K2 types in all three, also at sign-in |
| 9 | delete the package by hand, then repair by mouse only | K1 types again |
| 10 | uninstall; reinstall; update | no name left in any keyboard, no restart loop |
| 11 | open the interface of the driver as a normal user | same refusal as for Windows' own keyboard interface |
| 12 | real laptop, not the daily one: Bluetooth, PS/2 built-in, sleep | as 1, 5, 6 |

## Progress

- Done: facts, design, driver, INF, version resource, tests on Linux. `Cargo.toml` excludes the folder.
- Next: probe on the Dell; the owner sends the questions; VM (needs QEMU and the evaluation form, both for the owner to allow); then
  the installer part in `next/os-windows` (set and remove `UpperFilters`, read the table).
- Weakest points: the way of the mark to the hook is only reported; whether WHCP accepts a filter that a program attaches; whether
  Microsoft takes a sole proprietor.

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
[cont]: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/how-usb-devices-are-assigned-container-ids
[khs]: https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-kbdllhookstruct
[c39]: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/cm-prob-driver-failed-load
[tests]: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/the-testsigning-boot-configuration-option
[eval]: https://www.microsoft.com/en-us/evalcenter/evaluate-windows-11-enterprise
[qemu]: https://www.qemu.org/docs/master/system/devices/usb.html
[kdnet]: https://learn.microsoft.com/en-us/windows-hardware/drivers/debugger/setting-up-network-debugging-of-a-virtual-machine-host
[hlk]: https://learn.microsoft.com/en-us/windows-hardware/test/hlk/getstarted/windows-hlk-prerequisites
[vhlk]: https://learn.microsoft.com/en-us/windows-hardware/test/hlk/getstarted/getstarted-vhlk
[dec18]: https://techcommunity.microsoft.com/blog/hardware-dev-center/driver-certification-requirements-are-changing-attestation-signing-for-testing-w/4583417
[offer]: https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/driver-signing-offerings
[wdp]: https://support.microsoft.com/en-US/Windows/Hardware/Drivers/the-windows-driver-policy
[reg]: https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/hardware-program-register
[csbr]: https://cabforum.org/working-groups/code-signing/requirements/
[solep]: https://www.ssl.com/products/software-integrity/code-signing/ev-sole-proprietor/
[soleg]: https://www.ssl.com/guide/sole-proprietor-ev-application/
[jp]: https://codenote.net/ja/posts/ov-ev-code-signing-certificate-pricing-japan-2026/
[csc31]: https://cabforum.org/2025/11/17/ballot-csc-31-maximum-validity-reduction
[art]: https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart
[sign]: https://signpath.org/terms
[vdd]: https://github.com/VirtualDrivers/Virtual-Display-Driver
[osr]: https://community.osr.com/discussion/comment/297358/
[cql]: https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/static-tools-and-codeql
[sdv]: https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/static-driver-verifier
[qa]: https://learn.microsoft.com/en-us/answers/questions/5588206/windows-hardware-developer-program
[pnp]: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/pnp-device-installation-signing-requirements--windows-vista-and-later-
[umdf]: https://learn.microsoft.com/en-us/windows-hardware/drivers/wdf/supporting-kernel-mode-clients-in-umdf-drivers
