# Research: OS input/output, UI shell, Windows builds (2026-12-24)

Scope: keyrx rebuild (Rust, AGPL-3.0; Linux, Windows, macOS). Web research only.
`[n]` = URL in "Sources". **NC** = not confirmed. *Inference* = my reasoning, not a source.

## 0. Design constraints (summary)

1. A Windows kernel driver of our own is possible but costs: the programme needs an organisation and an EV cert
   [10]; attestation-signed drivers load today [8], but from H2 2027 production drivers must pass HLK and WHCP [21].
2. So the Windows default is user mode (LL hook + SendInput), with its limits: UIPI, secure
   desktop, 1 s hook timeout, no per-device identity [1][2][5][27]. A small driver that marks each key can
   add the identity: `24-windows-keyboards.md`.
3. Interception is not shippable inside an AGPL project (non-commercial clause) [12].
4. macOS needs the third-party Karabiner virtual HID (public domain, root daemon) or an
   Apple-granted entitlement [33][35][36].
5. Linux evdev grab + uinput releases itself on process death [45][46]; while grabbed, SysRq
   on the physical keyboard is bypassed [47][48].

## A1. Windows

| Mechanism | Suppress/remap | Per-device | Signing burden | Notes |
|---|---|---|---|---|
| WH_KEYBOARD_LL | yes (return non-zero) [1] | no field [4] | none (user mode) | removable silently on timeout [1] |
| Raw Input | no suppression API found (NC) | yes [3] | none | NOLEGACY only affects own app [6] |
| Interception | yes | yes | prebuilt drivers | licence, device cap, anti-cheat [12][13][14] |
| KMDF filter (kbfiltr) | yes, can delete/transform/insert [15] | yes | EV + Partner Center | WHCP for production from H2 2027 [21] |
| Marking filter (kbdaddid) | no, the hook does | yes, number in `dwExtraInfo` [22] | sold signed; source MIT | see `24` |
| VHF virtual HID | output only [16] | n/a | same | VHF source driver is kernel-mode only [16] |

**LL hook** [1]: on Windows 7+ a timed-out hook is "silently removed" and the app cannot know.
The maximum `LowLevelHooksTimeout` on Windows 10 1709+ is 1000 ms. It runs on the installing
thread, which needs a message loop. Microsoft advises a dedicated thread, or Raw Input for monitoring.
*Inference:* keep the callback allocation- and lock-free, and add a liveness probe (inject a
tagged key, check the hook saw it, reinstall if not).

**Telling devices apart.** Raw Input identifies the source device (`hDevice`) [3].
`KBDLLHOOKSTRUCT` has no device field [4]. PowerToys says it knows of no API that both sees
input and says which device it came from [27]. Reports agree that the hook runs before Raw Input and that a
stopped key never reaches it, so the two cannot be matched in time; not measured by us yet (`24`, section a).

**Elevation / UIPI.** `SendInput` only reaches equal or lower integrity, and neither the return
value nor `GetLastError` reports a UIPI block [2]. PowerToys: remaps do not work on an elevated
window unless the remapper is elevated [27].

**uiAccess=true** [5][11]: manifest flag; Authenticode signature (enforced regardless of
policy); installed under `%ProgramFiles%`, `%ProgramFiles(x86)%` or `system32`. Launched by an
admin user it runs at high IL; by a standard user at "medium+", which cannot reach elevated UI.
It never reaches system-IL UI. Microsoft says it is meant for assistive technologies only [11].

**Secure desktop / lock / UAC.** Global hooks cover only threads on the caller's desktop [7].
UAC prompts use the secure desktop by default [5]. PowerToys does not work on any password
screen [27]. Reaching system UI requires a SYSTEM process on that desktop [11]. Win+L and
Ctrl+Alt+Del cannot be remapped [27].

**Games / anti-cheat.** Some keyboard APIs bypass hook-based remaps, and PowerToys advises
against use in games [27]. Whether suppressing in an LL hook also suppresses Raw Input or
DirectInput for another process: NC (test on hardware). Injected events carry `LLKHF_INJECTED`
[4]. FACEIT lists Interception's drivers as forbidden [14]. Behaviour of each anti-cheat toward
LL hooks + SendInput: NC.

**SendInput** [2][9]: `KEYEVENTF_SCANCODE` (layout-independent), `_EXTENDEDKEY` (E0 prefix),
`_KEYUP`, `_UNICODE` (VK_PACKET text). `dwExtraInfo` can tag our own events [4][9]. It does
not reset already-held keys [2].

**Driver signing and cost.**
- EV certificate required for the Hardware Dev Center, for attestation and WHCP [8][17].
- Attestation: meant for testing, not on retail Windows Update, not for Windows Server [8][18]. Such drivers load on
  retail Windows ("indicates that Windows trusts the driver" [8]). From H2 2027 production drivers need WHCP and
  new partners get no attestation by default; installed ones keep working [21].
- Cross-signed drivers lost default trust with the April 2026 update (audit, then enforce);
  the policy page names WHCP and an allow list [19]. Its effect on attestation-signed: NC.
- EV price: about USD 250-380 per year from vendor/reseller pages [20]; current quotes NC.
  HLK: a test server and a real test PC; about 20 tests for a keyboard filter are reported (`24`, section c).

**Interception** [12]: LGPL 3.0 "for non-commercial purposes", commercial licences otherwise;
binary drivers may be redistributed only with use through the library; driver source only under
the commercial licence. Last release v1.0.1 (2017-05-12) [12b]; tested XP to Windows 10.
Only device numbers 0-9 per class are handled, so reconnect/sleep cycles can exhaust them until
reboot [13]. *Inference:* the non-commercial restriction is a "further restriction" under
GPLv3 §10, which AGPL mirrors [52], so do not link or bundle it. Legal advice: not obtained.

## A2. macOS

| Path | Can modify | Needs | Weak points |
|---|---|---|---|
| CGEventTap | yes (default tap) | Accessibility / PostEvent; listen-only: Input Monitoring [30] | silenced by secure input [31] |
| IOHIDManager seize | takes the device [29] | root + Input Monitoring [32][34] | needs a separate output path |
| Karabiner DriverKit virtual HID | virtual keyboard output | driver approval, root client [33] | third-party dependency, version-locked protocol |
| Own DriverKit dext / CoreHID virtual device | yes | Apple-granted entitlement [35][36] | approval delays of months reported [36] |

- **Permissions:** separate TCC services; reports of stale `IOHIDCheckAccess` results, and of
  system input freezing when Accessibility is revoked while an active tap runs [30] (forum reports).
- **Secure input:** while any process enables it, event taps receive no keystrokes, even from
  the background [31]. Effect on a seized device or virtual HID: NC.
- **Karabiner-DriverKit-VirtualHIDDevice** [33]: Unlicense; other apps may use it (header-only
  C++23 client, separate signed pkg with activate step); only root processes may send; the
  daemon rejects mismatched protocol versions; macOS 13+ (27 is Apple Silicon only).
  kanata (another Rust remapper) uses it: root, Input Monitoring and Accessibility [34].
- **Built-in keyboard:** macOS 26.4 beta broke virtual-HID remapping of the internal keyboard;
  Karabiner issue 4402 closed 2026-03-03 [37]. Current stable is v17.0.0 (2026-11-26) [37b].
  Behaviour of seize + virtual HID on current macOS: verify on hardware.
- **DriverKit entitlements:** request from Apple; `com.apple.developer.driverkit` plus HID
  transport/family entitlements; installing app needs `system-extension.install`;
  `family.hid.virtual.device` is reported defunct, CoreHID uses
  `com.apple.developer.hid.virtual.device` [35][36].
- **Notarization and cost:** Developer ID software needs notarization and hardened runtime [38].
  Apple Developer Program: USD 99 per year; waivers only for eligible non-profits, education,
  government [39].

## A3. Linux

- **Grab:** `EVIOCGRAB` is exclusive (`EBUSY` if held); closing the fd (including process death)
  ungrabs; `EVIOCREVOKE` also ungrabs [45].
- **uinput:** closing the fd destroys the virtual device [46], and unregistering an input
  device releases its held keys [47].
- **SysRq** (from kernel source): SysRq is an input *filter*; `input_pass_values` sends events
  only to the grab handle when a grab exists, so filters are skipped [47][48]. The virtual
  keyboard gets its own SysRq handler if it has `KEY_LEFTALT` [48]. So SysRq works only while
  the remapper forwards keys. A hung (not dead) remapper needs its own watchdog. Test on hardware.
- **Permissions:** `TAG+="uaccess"` gives an ACL to the active seat's user [49]; the rule file
  must sort before `73-seat-late.rules` [50]. *Inference:* uaccess on evdev/uinput lets every
  process of that session read and inject keys (keylogger surface), as broad as the `input`
  group while the session is active. A dedicated service user or small root helper that passes
  fds (logind-style) is tighter.
- **Service split** *(inference)*: unprivileged UI; small system service owning grab + uinput,
  IPC over a socket with peer-credential checks; `Type=notify` + `WatchdogSec` to kill a hung one.
- **libei / portals:** InputCapture starts only when the pointer crosses a barrier, apps cannot
  activate it, and the compositor may stop it at any time [51]. It cannot implement a remapper.
  libei via RemoteDesktop is an injection path (GNOME, KDE); InputCapture is missing on wlroots
  (third-party reports [51b]).

## A4. Fail-safe patterns

| OS | On process death | Hang case | Status |
|---|---|---|---|
| Linux | grab + virtual device released [45][46] | still grabbed: watchdog needed | source-verified |
| Windows | hook expected to vanish with the process | OS removes timed-out hook [1] | death case NC |
| macOS | tap/seize expected to end with the process | tap timeout/disable rules | both NC |
| Karabiner virtual HID | keys held by a dead client | daemon-side behaviour | NC |

Recommended *(inference)*: (1) emergency chord matched on **physical** keys in the input thread,
before any user mapping or script; (2) separate supervisor process expecting heartbeats from the
input thread, killing on silence; (3) on start/stop emit key-up for everything we hold;
(4) `--timeout` dev mode that exits by itself; (5) after N crashes, start in pass-through.

## B. UI shell

| | Tauri 2 | Daemon + browser | egui | Slint | iced | Dioxus |
|---|---|---|---|---|---|---|
| Rendering | OS webview [56] | user's browser | own (wgpu) | own | own (wgpu) | webview (desktop) [66] or Blitz (beta) [67] |
| Screen reader | webview; Narrator ok [60] | browser | AccessKit default [62]; "janky" [60] | Narrator good [60]; winit adapter off on master [63] | none [60][64] | webview ok [60]; Blitz uses AccessKit [67] |
| Japanese IME | works, preedit misplaced [60] | browser | Tab/candidate trouble, font needed [60] | preedit tofu, commit ok [60] | did not work [60] | works (webview) [60] |
| Licence | MIT/Apache-2 [57] | n/a | MIT/Apache [62] | GPLv3 / royalty-free / commercial [65] | MIT (NC here) | MIT/Apache [67] |
| Tray / update | built in [58][59] | none; DIY | extra crates | extra crates | extra crates | tray-icon [66]; updater NC |

[60] is an April 2025 survey on Windows; versions have moved since.

**Published measurements** (gui-bench, small app, 30 rows; one author's machines [61]):

| Framework | Stripped binary MB (macOS) | Window ms (macOS) | Footprint MB (macOS) | First content ms (Linux) | PSS max MB (Linux) |
|---|---|---|---|---|---|
| Tauri 2 | 6.8 | 163 | 22* | 245 | 182 |
| egui | 11.6 | 168 | 56 | 181 | 47 |
| iced 0.14 | 9.3 | 133 | 73 | 141 | 39 |
| Slint | 14.1 | 238 | 282 | 196 | 56 |
| Dioxus **native** (Blitz alpha) | 27.0 | 148 | 30 | 173 | 54 |

macOS: run 2026-12-09 arm64. Linux: run 2026-12-04, medians of the app/30-row cells (MB = 10^6
bytes), `powersave` governor, noisy host; the authors say read as orders of magnitude.
\* one process counted, so WebKit helpers are probably excluded. Linux and macOS columns are
different metrics. Windows figures: NC. Daemon + browser figures: none found.
Dioxus desktop (webview) was not measured. An older Linux test: Tauri 5 MB, iced 17, egui 18 [61b].

- **Webviews** [56]: WebView2 is evergreen (in Windows 10 1803+/11 [55]); WKWebView updates only
  with macOS; WebKitGTK version depends on the distro (largest test matrix).
- **Tauri WebView2 install modes** add 0 MB (bootstrapper) to about 127 MB (offline) [55].
- **Tauri updater:** signature mandatory; AppImage, `.app.tar.gz`, NSIS/MSI [58]. *Inference:*
  distro packages (deb/rpm) and a privileged Linux service need another update path.
- **Linux tray:** no click events and no tooltip [59].
- **Licences vs AGPL:** MIT/Apache are compatible. Slint under GPL-3.0-only [65] may be combined
  with AGPLv3 code under GPLv3 §13 [52]; the Slint part stays GPLv3. Royalty-free is for
  proprietary apps and does not help an AGPL project.
- **Daemon + browser** *(inference)*: smallest dependency set and browser accessibility/IME for
  free, but a localhost API that controls keystrokes needs auth, Origin/Host checks and CSRF
  protection; no tray without extra code.

## C. Building and signing

| Route | Result | Caveats |
|---|---|---|
| `cargo-xwin` (MSVC target on Linux) | works; accepts Microsoft SDK licence [53] | needs clang/LLVM; tests need Wine |
| `x86_64-pc-windows-gnu` | Tier 1, no MSVC licence [54] | no target maintainers listed; Tauri supports MSVC only [55] |
| Tauri NSIS from Linux | `tauri build --runner cargo-xwin --target x86_64-pc-windows-msvc` [55] | NSIS only (no MSI); "last resort", less tested; external signing tool |
| GitHub Actions | standard runners "free and unlimited on public repositories" [40] | larger runners billed [41] |

Public-repo runners [40]: `windows-latest` x64 4 CPU/16 GB, `windows-11-arm`; `macos-latest`
(arm64, 3 CPU/7 GB), Intel `macos-15-intel`/`macos-26-intel`. CI therefore removes any need to
build on the small Windows PC, and MSVC on a Windows runner avoids cross-build risk.
CI cannot verify real input behaviour (hooks, grab, TCC): hardware tests remain.

| Signing option | Price | Conditions |
|---|---|---|
| SignPath Foundation | free for accepted OSS [42] | OSI licence, **no commercial dual-licensing**, no proprietary components, verifiable reputation, CI-built, manual approval per release, discretionary |
| Azure Artifact Signing (ex Trusted Signing) | Basic USD 9.99/month, Premium 99.99; overage 0.005/signature [43] | paid subscription; organisations in US, CA, EU, UK, AU, NZ, **JP**, KR, SG, CH, NO, IL; **individuals only US/CA** [44]; no EV [44b], so not for drivers |
| EV certificate (CA) | about USD 250-380/year [20] | needed for Hardware Dev Center [17] |

SmartScreen reputation for Artifact Signing builds with download history [44b].
Basic includes 5,000 signatures/month [43b].

## D. Recommendation *(inference)*

1. Windows: LL hook + SendInput (scan codes), Raw Input for device listing only; per-device rules through a
   driver that marks keys (`24-windows-keyboards.md`); state that secure desktop and some games are unsupported. Optionally signed + uiAccess
   install, or an elevated mode. No driver backend that takes keys.
2. macOS: seize + Karabiner virtual HID, root daemon, unprivileged UI.
3. Linux: evdev + uinput system service with watchdog and narrow device access.
4. UI: Tauri 2 (accessibility/IME, tray, updater) talking to the daemon over local IPC, with the
   daemon fully usable without it.
5. Build on GitHub Actions; sign via SignPath (or Azure with a JP organisation).

## E. Open items to test on hardware

LL-hook suppression vs Raw Input games; hook/tap/seize release on process kill (Windows, macOS);
secure input with seized devices; internal Mac keyboard on macOS 26/27; SysRq under grab;
anti-cheat reaction to SendInput.

## Sources

1 https://learn.microsoft.com/en-us/windows/win32/winmsg/lowlevelkeyboardproc
2 https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput
3 https://learn.microsoft.com/en-us/windows/win32/inputdev/about-raw-input
4 https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-kbdllhookstruct
5 https://learn.microsoft.com/en-us/windows/security/application-security/application-control/user-account-control/settings-and-configuration
6 https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-rawinputdevice
7 https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowshookexw
8 https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/driver-signing-offerings
9 https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-keybdinput
10 https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/hardware-program-register
11 https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-securityoverview
12 https://github.com/oblitum/Interception (README, licenses/) ; 12b https://github.com/oblitum/Interception/releases/latest
13 https://github.com/oblitum/Interception/issues/25
14 https://support.faceit.com/hc/en-us/articles/360014237259--Forbidden-driver-error-message-and-blocked-drivers
15 https://learn.microsoft.com/en-us/previous-versions/windows/hardware/hid/keyboard-and-mouse-class-drivers
16 https://learn.microsoft.com/en-us/windows-hardware/drivers/hid/virtual-hid-framework--vhf-
17 https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/code-signing-reqs
18 https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/code-signing-attestation
19 https://support.microsoft.com/en-US/Windows/Hardware/Drivers/the-windows-driver-policy
20 https://www.ssl.com/certificates/ev ; https://www.ssldragon.com/ssl-certificates/code-signing/extended-validation/
21 https://techcommunity.microsoft.com/blog/hardware-dev-center/driver-certification-requirements-are-changing-attestation-signing-for-testing-w/4583417 (2026-12-18)
22 https://github.com/Applet-LLC/addid
27 https://learn.microsoft.com/en-us/windows/powertoys/keyboard-manager
29 https://opensource.apple.com/source/IOKitUser/IOKitUser-1726.41.1/hid.subproj/IOHIDManager.h.auto.html
30 https://developer.apple.com/forums/thread/828052 ; /thread/844416 ; /thread/857997 ; /thread/809431
31 https://developer.apple.com/library/archive/technotes/tn2150/_index.html
32 https://developer.apple.com/forums/thread/795686
33 https://github.com/pqrs-org/Karabiner-DriverKit-VirtualHIDDevice
34 https://github.com/jtroo/kanata/blob/main/docs/setup-macos.md
35 https://developer.apple.com/documentation/driverkit/requesting-entitlements-for-driverkit-development
36 https://developer.apple.com/forums/thread/840311 ; /thread/845599
37 https://github.com/pqrs-org/Karabiner-Elements/issues/4402 ; 37b https://github.com/pqrs-org/Karabiner-Elements/releases/latest
38 https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution
39 https://developer.apple.com/programs/whats-included/
40 https://docs.github.com/en/actions/reference/runners/github-hosted-runners
41 https://docs.github.com/en/billing/concepts/product-billing/github-actions
42 https://signpath.org/terms
43 https://prices.azure.com/api/retail/prices (serviceName "Trusted Signing") ; 43b https://azure.microsoft.com/en-us/pricing/details/artifact-signing/
44 https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart ; 44b https://learn.microsoft.com/en-us/azure/artifact-signing/faq
45 https://github.com/torvalds/linux/blob/master/drivers/input/evdev.c
46 https://github.com/torvalds/linux/blob/master/drivers/input/misc/uinput.c
47 https://github.com/torvalds/linux/blob/master/drivers/input/input.c
48 https://github.com/torvalds/linux/blob/master/drivers/tty/sysrq.c
49 https://www.freedesktop.org/software/systemd/man/latest/sd-login.html
50 https://discourse.nixos.org/t/adding-rules-to-udev-easy-or-a-consenus-best-practice/78323/12
51 https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.InputCapture.html
51b https://github.com/Adjoint-uk/cross-control/issues/46
52 https://www.gnu.org/licenses/gpl-3.0.txt (sections 10, 13)
53 https://github.com/rust-cross/cargo-xwin
54 https://doc.rust-lang.org/rustc/platform-support/windows-gnu.html
55 https://v2.tauri.app/distribute/windows-installer/
56 https://v2.tauri.app/reference/webview-versions/
57 https://github.com/tauri-apps/tauri
58 https://v2.tauri.app/plugin/updater/
59 https://v2.tauri.app/learn/system-tray/
60 https://www.boringcactus.com/2025/04/13/2025-survey-of-rust-gui-libraries.html
61 https://github.com/huacnlee/gui-bench (data/2026-12-09-macos-arm64, data/2026-12-04-linux-x64) ; 61b http://lukaskalbertodt.github.io/2023/02/03/tauri-iced-egui-performance-comparison.html
62 https://github.com/emilk/egui/blob/main/crates/eframe/Cargo.toml
63 https://github.com/slint-ui/slint/blob/master/internal/backends/winit/Cargo.toml
64 https://github.com/iced-rs/iced/issues/552
65 https://github.com/slint-ui/slint/blob/master/LICENSE.md
66 https://github.com/DioxusLabs/dioxus/blob/main/packages/desktop/Cargo.toml
67 https://github.com/DioxusLabs/blitz
