# The release line (package F)

State on 2026-12-25, branch `rebuild/2026-12-release`. Nothing was pushed,
tagged or published. All of it is in `scripts/release/` and
`.github/workflows/next.yml`; the workflow only calls the scripts.

```
 products
    |
 build.sh --> payload.sh --> package.sh --> finish.sh --> check.sh
 Linux: in    LICENSE,       .deb .tar.gz   source,       refuses a
 a container  notices,       setup.exe      SHA256SUMS    bad folder
 Windows:     SBOM, SOURCE   .zip
 cargo-xwin
 all.sh runs the whole row; files end up in target/dist/
```

## Make a release

Before the first one, see "Owner: by hand" below, above all the old workflows.

1. Raise `version` in the root `Cargo.toml` (tag `v1.1.0` exists already),
   `cargo check` so the lock files follow, commit, push.
2. GitHub → Actions → next → Run workflow → tick `make_draft_release`.
3. Read the draft, edit the notes, press Publish.

The same without CI: `scripts/release/all.sh` (needs a clean tree, `cargo-xwin`,
Docker), then `scripts/release/release-draft.sh --make-draft` (needs `gh`).
On um690-01 every heavy step goes through `work/slow.sh`.

## What is in which package

| Package | Holds | Depends on |
|---|---|---|
| `keyrx-service` (.deb, .tar.gz) | `keyrx`, `keyrx-lab`, unit `keyrx@.service`, udev rule, sysusers file, `keyrx-apps.desktop` (autostart and applications), the sign "K" with the settings page (`keyrx-tray`, entry "KeyRx", autostart), `keyrx-setup` with its question and rule for polkit, examples `01`–`08`, READMEs | libc6 ≥ 2.35, libgcc-s1 |
| `keyrx-app` (.deb, .tar.gz) | the window, desktop entry, icons, AppStream data, READMEs | `keyrx-service` of the same version, WebKitGTK 4.1, GTK 3, libsoup 3 |
| Windows setup.exe and .zip | `keyrx-lab.exe` only, `next/os-windows` is in the tree now, its line in `products` is not switched on | nothing |

Every package also has `LICENSE`, `THIRD-PARTY-LICENSES`,
`RUST-STD-COPYRIGHT.html` and `SOURCE`. Beside them: the source archive of the
commit, a CycloneDX SBOM per package and system, `SHA256SUMS`.

**Two packages, recommended and built.** Somebody who only wants the service
gets no WebKitGTK; the settings page opens in the browser that is there. The window is useless without the service,
so it depends on it.

**The names are `keyrx-service` and `keyrx-app`, not `keyrx`.** The old releases
made a Debian package called `keyrx` (`scripts/package.sh`, `release.yml`). A new
package of that name would be an upgrade of it: apt would delete
`/usr/local/bin/keyrx_daemon`. The final names are the owner's choice; `keyrx`
is only safe after the old program is gone (stage 7), with `Replaces`.

## Beside the old `keyrx_daemon`

| Thing | Old | New | Clash |
|---|---|---|---|
| package | `keyrx` | `keyrx-service`, `keyrx-app` | none |
| programs | `/usr/local/bin/keyrx_daemon`, `keyrx_compiler`, `keyrx-tray` | `/usr/bin/keyrx`, `keyrx-lab`, `keyrx-app` | none |
| units | `keyrx.service` (system and user) | `keyrx@.service` | none |
| udev | `99-keyrx.rules`: uinput → group `uinput` | `70-keyrx.rules`: uinput → group `keyrx` | the old rule wins; the unit is in both groups, so both programs can open `/dev/uinput` |
| groups | `keyrx` (user and group of the old system unit), `uinput` | `keyrx`, `uinput` | shared; purge removes one only if keyrx's install made it, nobody is in it and (`uinput`) no udev rule names it |
| `/etc/keyrx/` | `config.krx` | `NAME.conf` | shared folder; purge deletes only files holding nothing but `KEYRX_KEYBOARD` |
| state | none under `/var/lib` | `/var/lib/keyrx-NAME` | none |
| sockets | `$XDG_RUNTIME_DIR/keyrx-daemon.sock`, `/tmp/keyrx-daemon-UID.sock` | `/run/keyrx-NAME/control.sock`, `$XDG_RUNTIME_DIR/keyrx-next/` | none |
| user settings | `~/.config/keyrx` | `~/.config/keyrx-next` | none |
| menu, icon | `keyrx.desktop`, `keyrx-tray.desktop`, icon `keyrx` | `org.keyrx.app.desktop`, icon `org.keyrx.app` | none; both show as "keyrx"/"KeyRx" |

The udev rule on a real system: see "On two real desktops" in 21-linux-host.md. A rule that comes after ours and
gives `/dev/uinput` to a third group stops the unit; its error names the group
and the two lines to add (seen in `boot-smoke.sh`). An old daemon that takes all keyboards may also take the new
service's keyboard: the README says not to run both.

## `keyrx apps` at sign-in

`keyrx-service` puts `next/os-linux/system/keyrx-apps.desktop` into
`/etc/xdg/autostart` (a conffile, so an administrator's `Hidden=true` survives
upgrades) and into `/usr/share/applications` (KDE looks there for the right to
see windows). The package adds `TryExec=/usr/bin/keyrx`: after a removal the
conffile stays, and the session passes over it. It starts for every user of the
computer, also one without the service, where it waits and does nothing else.
The READMEs say what leaves it (the class name), how to switch it off, and that
GNOME on Wayland has no support.

The window needs no wrapper any more: it looks for the unit's socket itself.

## Maintainer scripts

- Install and every upgrade: `systemd-sysusers` for both groups (the first
  packages skipped it when `keyrx` existed, so `uinput` would never have come),
  reloads udev and systemd, says where the README is.
  **It enables and starts nothing** (`check.sh` refuses a package whose scripts
  do, or that installs into `/etc/systemd`).
- Upgrade: a running service goes on with the old program until restarted.
- Remove: stops running instances, the signs "K" and `keyrx apps`, and gives `/dev/uinput` back to root. Profiles, the choice of keyboard, the kept
  profile and the user's enable stay.
- Purge: removes the choice of keyboard, `/var/lib/keyrx-NAME`, enable links and
  the groups (see above). Profiles in home folders stay. If somebody had put a
  unit of the same name in `/etc/systemd/system` by hand, none of this is touched.

## Scripts

| Script | Does |
|---|---|
| `products` | the one list: package, program, systems, bundle |
| `shipped-examples` | which example files the service package carries |
| `versions.env` | pinned Rust, Node, pnpm, tools; highest glibc |
| `all.sh [linux\|windows]` | build, package, source archive, checksums, check |
| `build.sh`, `build-app.sh`, `inside.sh`, `build.Dockerfile`, `container.sh` | the build; Linux in an Ubuntu 22.04 image, from a copy of the files |
| `check.sh DIR`, `test-check.sh` | the checks, and proof that each fails when it should |
| `deb-roundtrip.sh`, `lintian.sh` | install, upgrade, remove, purge in containers; lintian, desktop and AppStream validators |
| `boot-smoke.sh` | the unit of the .deb under a booted systemd, on a pretend keyboard |
| `app-smoke.sh` | the packaged window on a virtual screen against a pretend service |
| `reproducible.sh` | builds again from a copy in another folder and compares with `target/dist` |
| `wine-check.sh` | Windows installer under Wine |
| `deny.sh`, `own-licences.sh`, `verify.sh`, `ui-walk.sh`, `lint.sh` | policy and gate |
| `notes.sh`, `release-draft.sh` | release notes from Conventional Commits; the GitHub draft |
| `../uinput-tests.sh` | with `KEYRX_BINARY=FILE` the tests run that `keyrx` |

`check.sh` requires: checksums match and list exactly the files; every package
and the source archive are there; one version and one clean commit
(`KEYRX_ALLOW_DIRTY=1` for trials); the licence texts and `SOURCE`; the licence
list names each program, and for the window the npm packages; unit, udev rule
and sysusers file as in `next/os-linux/system` (only the program's path differs
in the deb); READMEs in English and Japanese; desktop entry, icon, AppStream
data; no maintainer script that starts anything; no home folder, user or machine
name; **no Windows driver**: no `.sys .inf .cat .cer .pfx .pvk`, nothing named
`keyrxmark*`, and no program of the driver kind under any name; Linux programs
start, say the version and need no newer glibc than allowed.

## Licences

- **Lists:** `notices.py` reads `cargo tree` for the target (normal
  dependencies, no proc-macros), so new crates appear without an edit. For the
  window: its own workspace, the engine built as WebAssembly (`keyrx-web`, both
  variants), and the npm packages found in the source maps of the built pages
  (`npm_list.py`: `@tauri-apps/api`, `react`, `react-dom`, `scheduler`). Every
  one needs a text; one crate (`alloc-stdlib`) ships none and has it in
  `license-texts/`.
- Third-party crates: service 57, window 185 (and 4 npm), Windows 44.
- **Policy:** `deny.toml`, run by `deny.sh` on the root workspace and on the
  app's. MPL-2.0 is allowed (rhai's `smartstring`, and Tauri's CSS parts).
- **Own licence check** (`own-licences`, `own-licences.sh`, run by `deny.sh`):
  folders of this repository that may also be used under a second licence, today
  `next/windows-driver` (MIT). Each of their files must say so in its first
  lines and the text must be there. `SOURCE` in every package names them,
  although no package holds anything of the driver.

## Linux

- **Lowest glibc 2.35**: Ubuntu 22.04, Debian 12, or newer. Built on um690-01
  directly, `keyrx` asked for 2.39, so everything for Linux is built in the
  image. 2.35 and not 2.34 because of `hypot`, used by the script engine.
- The window also needs WebKitGTK 4.1 (not on RHEL 9 or Debian 11).
- The tar archives are for installing by hand; `system/README.md` in the service
  archive is the manual, with `/usr/local` paths.
- lintian: no error. Warnings: no man pages; `prerm` calls `systemctl` itself.

## Verified

| What | How | Result |
|---|---|---|
| whole release | `all.sh`, `check.sh` | 10 files, ok |
| checks fail when they should | `test-check.sh` | 38 of 38 broken cases caught |
| install → upgrade → remove → purge | `deb-roundtrip.sh`, Ubuntu 22.04 and Debian trixie, clean and beside a pretend old set-up (conffile switched off and upgraded); each also from the packages of the round before (`KEYRX_LAST`) | 8 of 8: nothing enabled or running; after purge the file list, the old files' contents and the groups are as before |
| unit | `systemd-analyze verify keyrx@alice` in those containers | nothing said about it |
| unit running | `boot-smoke.sh`: Ubuntu 22.04 and Debian trixie with systemd as process 1 | starts, `keyrx status` finds it, in groups `input` `keyrx` `uinput`, holds the pretend keyboard with a kept profile, active and never restarted after 40 s; also with `/dev/uinput` owned by `uinput`; with a third group it does not start and the journal names it |
| the round trip notices | purge changed to keep the state folder | it failed and named the files |
| packaged `keyrx` | `KEYRX_BINARY=… scripts/uinput-tests.sh safety`, pretend keyboards | 14 of 14 with the `keyrx` of the final .deb; with `/usr/bin/false` in its place it fails. One earlier run, at load 12, failed `layer_1_escape_alone_for_five_seconds` (the test allows 50 ms); three reruns and the whole file passed |
| packaged window | `app-smoke.sh`, looked at the picture | window up, title and keyboard drawn, connected ("はたらいています"), window class as in the desktop entry. No error line; the window finds the socket in `/run/keyrx-NAME` without a wrapper |
| reproducible | `reproducible.sh` | all 11 files byte for byte the same from two folders (last run of this round) |

## Sizes

Measured on version 1.1.0. Installed size is the deb's own figure.

| File | Bytes | Installed |
|---|---|---|
| `keyrx-service_…_amd64.deb` | 2,127,088 | 10,147 KiB (`keyrx` 5.3 MB, `keyrx-lab` 4.2 MB) |
| `keyrx-app_…_amd64.deb` | 2,085,444 | 6,885 KiB (program 6.1 MB), without WebKitGTK |
| `keyrx-service-…-linux-x86_64.tar.gz` | 4,132,619 | |
| `keyrx-app-…-linux-x86_64.tar.gz` | 2,684,355 | |
| Windows `setup.exe` / `.zip` | 1,569,239 / 1,910,475 | `keyrx-lab.exe` 5.0 MB |
| source archive | 12,605,871 | |

Times on um690-01 (queue not counted): `all.sh` with downloads and a warm cache
about 4 to 5 minutes, the second build of `reproducible.sh` about 5,
`deb-roundtrip.sh` about 4. The first run also builds the images (the build
image is several GB).

**Same bytes needed:** prefixes remapped, `SOURCE_DATE_EPOCH` = commit time,
`/Brepro` and `/DEBUG:NONE` on Windows, `CONST_RANDOM_SEED` = commit (rhai's
hashing takes random numbers at build time otherwise), and fixed paths inside
the build container (cargo names crates outside their workspace, as the app's
are, by their path).

## The Tauri app for Windows

`build-app.sh windows` builds pages and program with cargo-xwin in the image; a
step of its own, in no package. Tried before with an empty Tauri app, **not with
this one**. To ship it: a `windows` in its `products` line, the WebView2 runtime
in the installer, a Start menu entry.

## Windows

- Built on Linux with cargo-xwin, C runtime linked in.
- Installer: NSIS in a container. Per user, no administrator rights,
  `%LOCALAPPDATA%\Programs\keyrx`, entry in "Installed apps". An upgrade removes
  the old version first. Uninstall deletes exactly what was installed;
  `%APPDATA%` and files the user added stay. Not added to PATH.
- **Prepared for `next/os-windows`:** its line in `products` (commented out)
  puts its program in the packages; `installer.nsi` marks the two places
  (`PROGRAM`) for what it needs after install and before uninstall. Nothing was
  assumed about it. Only the `service` bundle can go into the installer today.
- **With the sign in the tray** (`next/os-windows-tray/tools/setup.sh PROGRAMS OUT.exe [SETTINGS.toml]`): one file that installs `keyrx.exe`, `keyrx-background.exe` and
  `keyrx-tray.exe`, a Start menu entry and, for a user who has none, a settings file; then it starts keyrx. Same `installer.nsi`. Not a release: nothing is signed.
- A driver: the installer never has administrator rights. Our test driver must
  not ship (checked). Another signed driver would be its own elevated installer.

### For the Dell (nothing was run on Windows)

1. `Get-FileHash` of the files equals `SHA256SUMS`.
2. Installer: note what SmartScreen and the antivirus say; no UAC prompt.
3. "Installed apps" shows keyrx with the version and uninstalls it.
4. `keyrx-lab.exe --help` from the folder and from the zip.
5. Uninstall with an own file in the folder and settings in `%APPDATA%\keyrx`:
   both stay, nothing else.
6. `…-setup.exe /S` and `uninstall.exe /S` do the same silently.

Under Wine, final installer: install, upgrade, start of `keyrx-lab.exe` and
uninstall as expected, leaving only the user's own file.

## Signing

Nothing is signed; no certificate or key was made or bought. Windows says
"Windows protected your PC" (More info → Run anyway). Linux: no signed apt
repository; `SHA256SUMS` guards against damage, not against a forger. Hooks:
`KEYRX_SIGN_CMD` (programs and installer), `KEYRX_UNINSTALLER_SIGN_CMD` (inside
the tools image, which has no signer). Not tried. Signed files are no longer
reproducible.

## CI (`.github/workflows/next.yml`)

Jobs `check`, `package` (90 minutes at most: the first run builds images;
keeps the files and the window's picture 14 days), `app` (the window: unit
tests, its core, walks in a browser), `windows-tests`, `macos-tests`, `uinput`
(allowed to fail) and `draft-release` (only by hand with the box ticked; the
only one that may write). Actions pinned by commit SHA. `lint.sh` passes
(actionlint, shellcheck). `deny.sh` passes today. It runs for
every push since 27 December 2026; what the first runs found was in the tests,
not in the programs.

## Found on the way (not this package's folders)

- `next/app/src-tauri/Cargo.lock` did not follow `keyrx-config`: a locked build
  failed. Fixed in its own commit.
- `next/profile/src/apart.rs`: `SPACE_BYTES` is unused on Windows (a warning).
- The app's own version says 0.1.0; packages use the workspace version.

## Not checked

- Anything of the packages on real Windows, a real desktop or a real keyboard.
- The unit on a real computer. In the booted container there is no udevd (the
  test gives the nodes their groups itself), no logind, no desktop, no key is
  pressed, and Docker's seccomp and AppArmor are off; the container has
  `SYS_ADMIN` so that systemd can build the unit's sandbox.
- `apt` upgrade while the service runs.
- `boot-smoke.sh` is not in CI.
- Another build machine for reproducibility; the Ubuntu and Debian packages in
  the images are not pinned.
- A lawyer's view of the licences.

## Owner: by hand, and why

1. **Before any version tag exists: switch off `release.yml` and
   `build-installer.yml`.** Both start on a `v*.*.*` tag and publish the old
   programs by themselves; publishing a draft of this line creates such a tag.
2. Decide the package names (above).
3. Push and enable Actions; publish the draft.
4. A signing certificate, or releasing unsigned.
5. A maintainer address for the packages (placeholder `noreply@keyrx.invalid`).
6. The first run on the Dell.

## Old files this line replaces at stage 7 (not deleted)

- Workflows: `release.yml`, `build-installer.yml` (see 1: sooner),
  `ci.yml.disabled`, `cli-tests.yml.disabled`, `e2e-auto.yml`, `ui-tests.yml`,
  `wasm.yml`.
- `keyrx-installer.iss`, `scripts/build.sh`, `package.sh`, `sync-version.sh`,
  `build_installer.ps1`, `build_msi_wrapper.ps1`, `build_windows_installer.ps1`,
  `build_windows_simple.ps1`, `scripts/installer/`, `scripts/nsis/`,
  `scripts/wix/`, `scripts/install.sh`.
