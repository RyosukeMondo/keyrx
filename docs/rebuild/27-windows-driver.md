# Windows: our own marking driver

State of the facts: 2026-12-25. **C** = confirmed in a primary source, **R** = reported by somebody else, **NF** = not
found, *I* = our inference, **M** = measured here. Continues `24-windows-keyboards.md`, section c.

## Answer

- **Possible.** Code: `next/windows-driver/` (driver 264 lines of C). It compiles on Linux, Microsoft's InfVerif calls
  the INF valid. **It was never signed, installed, loaded or run.**
- **Only on external keyboards the user chose.** The built-in one is never marked. This makes a lock-out unlikely, not impossible.
- **Windows can take the driver off a keyboard again** (driver update, another USB port). The keyboard then types, its own rules stop,
  keyrx says so and offers one click to repair.
- **Signing is the open part, not the code.** Path 1: about 570 USD in the first year, 460 later, plus a test PC if none is
  spare; 7 to 21 weeks, plan 20. No source says that Microsoft accepts a sole proprietor. Ask before paying.
- **Needed:** the probe measured it (document 24, second run).
- **Pay nothing before:** a short test on the PC shows that stopped keys give no Raw Input (else no driver is needed); the VM test passes; the HLK was tried once with a test
  signature; Microsoft and the CA said yes.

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
| Somebody already wrote a value | it stays. keyrx sees no mark |
| Ours? | not `LLKHF_INJECTED`, **and** the tag, **and** the number is in the table |
| Number or hash? | a number counted up: no collisions. The last one is in a volatile registry key, so none returns when the driver is only unloaded. **After an uninstall it starts at 1 again** (the key of the service is deleted, *I*), so keyrx forgets a number when its interface goes: `Marked` in `mark.rs`; two keyboards with one number are none. After 65535 the next keyboard stays unmarked |
| Table | an enabled device interface plus the number on it. The framework enables it "when the device starts" and disables it "when the device stops" ([C][iface]). A second connection is refused, as [Microsoft describes][conn], so nothing passes unmarked while a number is shown. A plain device property would survive a restart ([C][persist]) and lie |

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
  disable/enabling a keyboard" ([C][hidc]). **Uninstall:** our name out of every keyboard, unplugged ones too, then the package.

### In keyrx, for `next/os-windows`

- `Mark::read(dwExtraInfo)` and `Marked` (the table) are ready and tested in `next/windows-driver/test/mark.rs`.
- **Missing mark, the one rule:** the profile always loads. Rules that name an unmarked keyboard are off, that keyboard gets the `"*"` rules,
  and keyrx shows it as in the message above. Never a guess. Reason: a mark can go at any time, by an update or a pulled plug; refusing
  the profile would then stop every rule. Documents 13 and 24 still say "refused" and must follow.
- When an interface goes, keys still held on that keyboard are let go.

## 2. A signed driver

### Test signature and test machine

| Fact | |
|---|---|
| `bcdedit -set TESTSIGNING ON`; Secure Boot must be off, "BitLocker may also affect" it, "Test Mode" on the desktop | C [Microsoft][tests] |
| Only in a VM. Never on a daily PC: it accepts drivers "any certificate can sign" | C same |
| Windows 11 Enterprise 26H2 evaluation, ISO, x64, 90 days, after a registration form. Later the PC "will shut down every hour" | C [Evaluation Center][eval]. Its text speaks of use "on behalf of their organization" |
| On KVM: `-device usb-kbd,serial=A` and `serial=B`, or without serial for "same model, no serial"; a real one with `usb-host` | C [QEMU][qemu], source `hw/usb/bus.c` |
| QEMU is not installed on this machine (a container could hold it) | M |
| **HLK: "Test systems are not supported in a virtual PC or any third-party Hypervisor environment"** | C [prerequisites][hlk]. So **one** real PC only for tests, wiped, Secure Boot off for some; the controller may be a VM under Hyper-V on another PC ([VHLK][vhlk]) |
| Preproduction signature: loads with Secure Boot on, but only on PCs whose Secure Boot keys were cleared and replaced by Microsoft's test keys | C [preproduction][pre]. Comes from the same portal, so it needs the account. For our own test PC, not for users |

### Rules for a real signature

| Fact | |
|---|---|
| "Beginning in the second half of 2027" production drivers must pass HLK and be signed by WHCP | C [Microsoft, 2026-12-18][dec18] |
| From then attestation "won't be enabled for new accounts by default"; installed drivers are not revoked; how normal PCs treat attested drivers later is open | C same |
| Non-PnP drivers: **new** partners change from the second half of 2027; the first half of 2028 is the end for **existing** ones. The guide on what counts as non-PnP is not published. **Our kind: unclear** | C same |
| Own kernel signers: a PC loads drivers signed by its owner. Not Home; Windows 11 24H2 or later; Secure Boot on with own keys; "a reset of Windows is required" | C [custom signers][cks]. No account, no fee. Only for a PC one owns and may wipe |
| Already today attestation is "for testing purposes only" | C [signing options][offer] |
| Since April 2026 old cross-signed drivers are not trusted by default; the text names only WHCP and a list | C [driver policy][wdp]. A public question whether attested ones count: no answer found. R: no difference seen ([OpenInputBridge][oib]) |
| Account: EV certificate, Entra ID administrator, legal contact, questionnaire. D-U-N-S can be skipped ("I don't have D-U-N-S number") | C [register][reg]. Only "organization" and "company" are named; **sole proprietor: NF** |
| EV for a sole proprietor exists in the rules; needs a government registration and a face-to-face check by a notary, lawyer or accountant | C [CA/B Forum][csbr] |
| SSL.com sells it: "No business entity required", and names Partner Center access as a use; yet applicants "must appear in a qualified independent business listing" such as Dun & Bradstreet | C [product][solep], [guide][soleg]; it is a seller's promise, not Microsoft's |
| In Japan Sectigo Japan takes sole proprietors with 開業届 | R [comparison, June 2026][jp] |
| Certificates last at most 460 days since 2026-03-01 | C [CSC-31][csc31] |
| Azure Artifact Signing: organisations in Japan yes, individuals only USA and Canada; no EV; not for drivers | C [quickstart][art]; drivers: C "Signing with the Partner Center is kernel-mode signing" |
| SignPath: free for open source, and it does sign a **user-mode** driver | C [terms][sign], [Virtual Display Driver][vdd]. A kernel driver: no, only Microsoft can |
| HLK size: about 20 tests with `Class=Keyboard`, 69 with `System`; an experienced Japanese firm needed 8 weeks for both signatures (July to September 2026) | R [OpenInputBridge][oib], document 24 |
| Tests for "software and filter drivers" rose "from 22 to 41" in February 2026 | C [Microsoft][hlk41]. The text is about file system filters; the firm's 20 are later. For us 20 to 41, more if we count as a "software device" (*I*) |
| HLK needs a CodeQL result; SDV is "no longer supported" | C [CodeQL][cql], [SDV][sdv] |
| Fee per submission | NF today |

### Paths for one person in Japan

1 USD = 155 JPY (assumed). Prices from [the June 2026 comparison][jp] (with tax) or the seller's page. Weeks are estimates (*I*).

| | **1. Own account, HLK (recommended)** | 2. A firm signs for us | 3. No signature for others |
|---|---|---|---|
| Steps | D-U-N-S; EV; Entra tenant; account; HLK on real PCs; submit | find one; it reviews, tests and submits under its name | keyrx without rules per keyboard on Windows; driver only as source. For one own PC: own kernel signers |
| Papers | ID, 開業届, D-U-N-S, phone in a listing, English form with notary | a contract | none |
| First year | Sectigo Japan EV 71,500 + token 16,500 JPY = **568 USD**. GlobalSign 85,800 + 16,500 = 660 (sole proprietor NF). SSL.com 359 + key storage: own HSM 75 plus its rent, or its cloud 100 a month | 0 to ? | 0 |
| Later years | **461 USD** (GlobalSign 554) | 0 to ? | 0 |
| Also | one PC only for tests (0 if spare; else ?), a second with Windows Pro for the controller, notary ? | | an adapter in hardware for those who need it (document 24) |
| Weeks | 7 to 21: D-U-N-S 1 (paid) to 6 (free) (R [comparison][jp]), EV 1-3, account 1-4 (some wait without an answer, R [Q&A][qa]), HLK 4-8 | ? | 0 |
| Can fail | Microsoft wants a company; the CA refuses; an HLK test does not fit a filter; the certificate must be bought again **every** year to send an update | nobody wants the risk; every update waits for them | |

Steps of path 1, each a gate: (a) probe on the Dell; (b) VM test; (c) HLK rehearsal on the real test PC with a test signature: before any
payment, if it runs without an account (*I*); (d) the questions below; (e) D-U-N-S; (f) EV; (g) account; (h) HLK, then release.
An account before July 2027 brings the quick signature for testers only. Useful, not decisive: a release needs the HLK either way.
Signed versions stay valid without a certificate, so the driver should change almost never.
If Microsoft wants a company, a 合同会社 opens the way but costs much more than the certificate; not compared here.

### Plan B again: UMDF in place of the USB keyboard driver

Cheaper to sign today: on x64 an ordinary certificate on the catalog is enough ([C][pnp]). **But it does not do the job.** `kbdhid` makes the
event; a HID driver below it only delivers reports and cannot write `ExtraInformation` (*I*). It could announce "keyboard 2 sent something",
a guess when two type together, and it answers for the whole keyboard, per model, USB only. A UMDF *filter* gets requests only at
`PASSIVE_LEVEL` and no internal device control ([C][umdf]). **Rejected**; document 24 rated it too well.

### Questions only they can answer (drafts, not sent)

**Microsoft, Partner Center hardware support**
> 1. I am a sole proprietor in Japan without a company. Can I join the Windows Hardware Developer Program with an EV certificate issued to a sole proprietor?
> 2. My KMDF driver is an upper filter below kbdclass. It is installed by a primitive driver INF, and my program adds it to the UpperFilters of keyboards the user selects. Is this a PnP or a non-PnP driver under the rules of 18 December 2026, and is this way of installing accepted for WHCP?
> 3. Windows deletes UpperFilters when a device driver is reinstalled. Is there a supported way to keep a filter on one keyboard without listing its model in an INF?
> 4. Will attestation-signed drivers load on retail Windows 11 with the Windows Driver Policy enforced, now and after mid-2027?
> 5. Which HLK target do we select, a keyboard device or "Software Device", and which tests apply?

> 1. 日本の個人事業主で、法人はありません。個人事業主名義のEV証明書で Windows Hardware Developer Program に登録できますか。
> 2. kbdclass の下に入る KMDF の上位フィルターです。プリミティブ ドライバーの INF で導入し、利用者が選んだキーボードの UpperFilters にだけ、当方のプログラムが追加します。2026年12月18日の新しい規則では PnP と非PnP のどちらですか。この導入方法は WHCP で認められますか。
> 3. デバイス ドライバーを入れ直すと UpperFilters は削除されます。INF に機種を書かずに、特定のキーボードのフィルターを維持する正式な方法はありますか。
> 4. 構成証明署名のドライバーは、Windows Driver Policy が有効な一般の Windows 11 で、現在と2027年後半以降に読み込まれますか。
> 5. HLK ではキーボード デバイスと「Software Device」のどちらを対象に選びますか。必要なテストはどれですか。

**CA (Sectigo Japan, GlobalSign, SSL.com)**
> Do you issue an EV code signing certificate to a sole proprietor in Japan without a registered company, for the Microsoft hardware program? Which papers do you need (開業届, trade name registration, D-U-N-S, notary), which name appears in it, is the token sent to Japan, and what is the full price for the first and the second year?

> 法人登記のない日本の個人事業主に、Microsoft のハードウェア プログラム登録用のEVコードサイニング証明書を発行できますか。必要書類（開業届、商号登記、D-U-N-S、公証など）、証明書に載る名義、トークンの日本への発送、初年度と2年目の総額を教えてください。

## 3. Code

| Check | Result (M, 2026-12-25) |
|---|---|
| `next/windows-driver/check.sh` | 31 mark vectors in C, the same file in Rust, `driver.c` on a pretend Windows with 11 forced failures: pass. It checks queue, power, routing, send flags, IRQL and open handles. 21 deliberate mistakes: 0 missed; the first version of the test missed 10 of 20. `test/mistakes.sh` repeats this each time |
| `build.sh` in a container, no network: clang-cl 19, WDK and SDK 10.0.28000.3231 from NuGet, `/W4 /WX /kernel /guard:cf` | no warning; `keyrxmark.sys` 22,016 bytes, unsigned. Container: `debian:stable-slim` with clang, clang-tools, lld, llvm, wine; `LLVM=-19` |
| Microsoft's `infverif.exe` in Wine, `/w` and `/h` | valid; three broken or class-wide variants refused by `/w` |
| `clang-cl --analyze` | nothing reported; a planted null pointer is found. It knows no Windows rules such as IRQL. (The clang-tidy run named here before had checked nothing) |
| **Loaded, run, signed; `/analyze`, CodeQL, Driver Verifier, HLK** | **not done**; need Windows |

- **Licence of the WDK:** "install and use any number of copies … to design, develop and test your programs" for Windows; not "publish the
  software for others to copy". So building on Linux is not excluded (*I*), and the packages never go into git.
- **Open:** the WDK forbids putting its library code under a licence that demands source; a small part of it is linked into the `.sys`, and
  ours is AGPL. The simple way out is a second, permissive licence (MIT) for this folder. No legal advice taken; **the owner decides.**
- The Linux linker leaves odd extra sections. Use its result for checks and the VM; build a release with Microsoft's tools.
- Written from Microsoft's documentation; the code of the sample `kbfiltr` was not opened.

CI job for later: `next/windows-driver/ci-job.yaml`, **not enabled and not tried**.

## Test plan for the VM

`next/windows-driver/vm-tests.md`, 16 tests, **none run yet**. New after the review: driver installed again (4a), other port (4b), upgrade in
place (4c), AltGr, number pad, Japanese keys and Filter Keys (2), way back without any keyboard (8, 9), number 1 again (10), false spare (10a).

## Progress

- Done: facts, design, driver, INF, version resource, tests on Linux; review of 2026-12-25 worked in. `Cargo.toml` excludes the folder.
- Next: the owner sends the questions; VM (needs QEMU and the evaluation form, both for the owner to allow); then
  the helper and the comparison in `next/os-windows`; documents 13 and 24 follow the rule for a missing mark.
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
[khs]: https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-kbdllhookstruct
[c39]: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/cm-prob-driver-failed-load
[tests]: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/the-testsigning-boot-configuration-option
[eval]: https://www.microsoft.com/en-us/evalcenter/evaluate-windows-11-enterprise
[qemu]: https://www.qemu.org/docs/master/system/devices/usb.html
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
[cql]: https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/static-tools-and-codeql
[sdv]: https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/static-driver-verifier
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
