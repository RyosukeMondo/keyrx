# The release line (package F)

State on 2026-12-25, branch `rebuild/2026-12-release`. Nothing was pushed or
published. All of it is in `scripts/release/` and `.github/workflows/next.yml`;
the workflow only calls the scripts.

```
 products ─┐
           v
 build.sh ──> payload.sh ──> package.sh ──> finish.sh ──> check.sh
 (cargo,      (LICENSE,      (.tar.gz .deb  (source,      (refuses a bad
  xwin)        notices,       setup.exe      SHA256SUMS)   folder)
               SBOM, SOURCE,  .zip)
               examples)
        all.sh runs the whole row; files end up in target/dist/
```

## Make a release

Before the first one, see "Owner: by hand" below, above all the old workflows.

1. Raise `version` in the root `Cargo.toml` (tag `v1.1.0` exists already),
   `cargo check` so `Cargo.lock` follows, commit, push.
2. GitHub → Actions → next → Run workflow → tick `make_draft_release`.
3. Read the draft, edit the notes, press Publish.

The same without CI: `scripts/release/all.sh` (needs a clean tree, `cargo-xwin`,
Docker), then `scripts/release/release-draft.sh --make-draft` (needs `gh`).

## Scripts

| Script | Does |
|---|---|
| `products` | the one list: `package program`; `keyrx-host keyrx` is one more line |
| `shipped-examples` | which example files every package carries (`01-` to `08-*.rhai`) |
| `versions.env` | pinned Rust, cargo-xwin, cargo-deny, wasm-pack; highest glibc |
| `all.sh [linux\|windows]` | build, package, source archive, checksums, check |
| `check.sh DIR` | see below; `test-check.sh` proves that it fails when it should |
| `reproducible.sh` | releases twice from two folders and compares every file |
| `deb-roundtrip.sh [IMAGE]`, `lintian.sh` | install, start, purge in a container; lintian |
| `wine-check.sh` | Windows installer under Wine: install, upgrade, start, uninstall |
| `deny.sh` (`deny.toml`) | licences, advisories, sources of `next/*` |
| `own-licences.sh` (`own-licences`) | folders with a second licence: text there, SPDX line in every file; run by `deny.sh` |
| `verify.sh`, `ui-walk.sh`, `lint.sh` | fmt/clippy/tests; page walks; shellcheck and actionlint |
| `build-app.sh linux\|windows` | the Tauri app, in a container image (separate step) |
| `notes.sh`, `release-draft.sh` | release notes; the GitHub draft |

`check.sh` requires: checksums match and list exactly the files; every package
and the source archive are there; one version in file names, `SOURCE`, the deb
and the SBOM; one commit, not a dirty one (`KEYRX_ALLOW_DIRTY=1` for trials);
`LICENSE` identical to the repository's, the licence list naming each program,
`SOURCE`, the examples; no home folder, user or machine name (the source archive
is not searched, it is the public repository); Linux programs start with
`--help`, ask for no newer glibc than allowed, and say the version if they have
`--version`; Windows programs need no `vcruntime140.dll`.

## What is in a package

Programs, `LICENSE`, `THIRD-PARTY-LICENSES` (full texts of what is linked, per
target), `RUST-STD-COPYRIGHT.html`, `SOURCE` (version, commit, address of
exactly this version) and `examples/`. Beside the packages: the source archive
of the commit, a CycloneDX SBOM per system and `SHA256SUMS`.

- **Licence list:** `notices.py`, not cargo-about. It reads `cargo tree` for the
  target (normal dependencies, no proc-macros), so a new dependency appears
  without an edit. A crate that ships no licence file gets the standard text of
  the Rust toolchain; if there is none, the build fails. Tried with the
  dependency tree of `keyrx-migrate`, which has `rhai` and `smartstring`
  (MPL-2.0+): 77 crates listed, and `cargo deny check licenses` accepts the old
  compiler's tree. So `next/script` needs no change here.
- **Release notes:** `notes.sh` makes a draft from Conventional Commits since
  the last `v*` tag (no new tool). `CHANGELOG.md` stays hand-written.

## Linux

- **Lowest glibc: 2.34** (`objdump -T`), so Ubuntu 22.04, Debian 12, RHEL 9 or
  newer. The limit is `GLIBC_MAX` in `versions.env`; the deb's `Depends` is
  measured from the programs. Debian 11 (2.31) is out.
- deb: `/usr/bin/`, `/usr/share/doc/keyrx/`. No service, udev rule or
  maintainer script: `keyrx-host` will need them (and `check.sh`, the round
  trip and this file then, too).
- Verified on `debian:bookworm-slim` and `ubuntu:22.04`: apt installs it, the
  program starts, purge leaves nothing but the user's own `~/.config/keyrx`.
- lintian: one warning, `no-manual-page`. No errors.

## Windows

- Built on Linux with cargo-xwin, C runtime linked in (without that the program
  asked for `VCRUNTIME140.dll`, which a fresh Windows may not have).
- Installer: NSIS in a container (`tools.Dockerfile`). Per user, no
  administrator rights, `%LOCALAPPDATA%\Programs\keyrx`, entry in "Installed
  apps". An upgrade removes the old version first. Uninstall deletes exactly the
  files that were installed; `%APPDATA%` and files the user added stay.
- **Not added to PATH**, no Start menu entry: today's program is a command line
  tool. To decide when `keyrx` is released.
- A later driver: the installer never has administrator rights, so a driver is
  its own elevated installer, offered as one more `Section` in `installer.nsi`.
  Nothing is built for it.

### For the Dell (not run on Windows: not the program, not the installer)

Under Wine on um690-01: silent install, install again, `--help`, uninstall with
only the user's own file left. Wine is not Windows. Copy `…-setup.exe`,
`…-windows-x86_64.zip` and `SHA256SUMS`, then:

1. `Get-FileHash` of both equals the line in `SHA256SUMS`.
2. Double-click the installer: note what SmartScreen and the antivirus say; no
   UAC prompt may appear.
3. Licence page, install. Files are in `%LOCALAPPDATA%\Programs\keyrx`.
4. "Installed apps" shows keyrx with the version and uninstalls it.
5. `keyrx-lab.exe --help` in PowerShell, from the folder and from the unzipped
   zip; `keyrx-lab.exe check examples\03-vim-navigation.rhai` once it reads scripts.
6. Install over itself while a program of it is running: a clear message?
7. Put a file in the folder and settings in `%APPDATA%\keyrx`, uninstall: both
   stay, nothing else.
8. `…-setup.exe /S` and `uninstall.exe /S` do the same silently.

## Signing

Nothing is signed; no certificate was bought or made. Users see: Windows
SmartScreen "Windows protected your PC", publisher unknown (More info → Run
anyway); some antivirus products may hold back a keyboard tool; browsers may
warn about the download. Linux: nothing, but there is no signed apt repository
either; `SHA256SUMS` only guards against damage, not against a forger.

Hook: `KEYRX_SIGN_CMD=/path/to/cmd` is called with each program and with the
installer, and signs in place. The uninstaller is written inside the container,
so it has its own `KEYRX_UNINSTALLER_SIGN_CMD` (a command inside that image,
which has no network and no signing tool today). Not tried with a real signer.
Signed files are no longer byte-for-byte reproducible.

## The Tauri app (`next/app`, not on this branch yet)

`scripts/release/build-app.sh linux|windows [APP_DIR]` builds in the image of
`app.Dockerfile` (Ubuntu 22.04, webkit2gtk 4.1, cargo-xwin). Tried with a
throwaway empty Tauri 2 app: Linux 9.9 MB (glibc 2.34) in 3 m 05 s, Windows
8.3 MB in 2 m 19 s. Neither was started. Image 3.2 GB.

Still to do when the app exists:

- its front end must be built before (the image has no Node.js);
- commit a `Cargo.lock` that Rust 1.95 accepts (the newest `cargo-platform`
  asks for 1.97: resolve with `CARGO_RESOLVER_INCOMPATIBLE_RUST_VERSIONS=fallback`);
- packaging: a line in `products` is **not** enough for it. It needs
  `build.sh` to call this step, `Depends` on webkit2gtk and GTK in the deb, a
  `.desktop` file and icons, a Start menu entry, the WebView2 runtime check on
  Windows, and the licences of its JavaScript (the list covers Rust only);
- the CI file does not call this step, and `next-packages.sh` leaves `next/app`
  out of the gate.

## CI (`.github/workflows/next.yml`)

Jobs: `check` (lint, fmt, clippy, tests, page walks, cargo deny), `package`
(all of the above scripts for the files, artifacts kept 14 days),
`windows-tests`, `uinput` (**allowed to fail**: whether hosted runners have
uinput is not verified; it says so if `scripts/uinput-tests.sh` is absent) and
`draft-release` (only by hand with the box ticked; the only job that may write).
Actions are pinned by commit SHA.

Locally run: lint (actionlint 1.7.12, shellcheck 0.11.0), `verify.sh all`, the
page walks, every packaging script. Windows tests: cross-compiled and run under
Wine, all pass except the two in `architecture.rs`, which call `cargo` (not in
that image). **Not run:** the workflow itself, `ci-setup.sh`, `ci-uinput.sh`,
`release-draft.sh` beyond its refusal.

**`check` will fail today**, rightly: `cargo deny` reports RUSTSEC-2026-0659 in
`serde_json` 1.0.149, which the released program links (the affected use, maps
with `bool` keys, was not searched for). Fix: `cargo update -p serde_json`
(≥ 1.0.156). `Cargo.lock` is not this package's to change.

## Measured (um690-01, 16 threads, `-j5`, crates already downloaded)

| File, version 1.1.0 | Bytes |
|---|---|
| `keyrx-lab` (Linux) | 1,185,680 |
| `keyrx-lab.exe` | 1,240,064 |
| `.deb` | 485,044 |
| `.tar.gz` | 602,070 |
| `setup.exe` | 617,973 |
| `.zip` | 599,053 |
| source archive | 11,672,109 |

| Step | Time |
|---|---|
| `all.sh`, empty target folder | 119 s |
| `build.sh`, one target | about 20 s |
| `test-check.sh` | 111 s |
| `reproducible.sh` (two full releases) | 291 s |

**Reproducible:** all eight files identical from two different folders
(`reproducible.sh`), with no home path inside. It needed: `--remap-path-prefix`,
`SOURCE_DATE_EPOCH` = commit time, `/Brepro` and `/DEBUG:NONE` (the PDB identity
differed by folder). Not compared: another machine, another user's `CARGO_HOME`,
CI against local, another NSIS (the Debian packages in the image are not pinned).

## Not checked

- Anything on real Windows; anything on GitHub.
- Whether a release of another Linux build machine still needs only glibc 2.34
  (`check.sh` would fail if not).
- Licences: the texts are collected and `cargo deny` applies the policy; no
  lawyer read it, in particular not the linked Microsoft C runtime beside AGPL.
- Tests of the failures of `deny.sh` are not in `test-check.sh` (by hand: without
  `MIT` in the policy it exits with 4).

## Owner: by hand, and why

1. **Before any version tag exists: switch off `release.yml` and
   `build-installer.yml`.** Both start on a `v*.*.*` tag and **publish** the old
   programs by themselves. Publishing a draft of this line creates such a tag, so
   they would start and add to or replace that release. They were not touched.
2. Push, and enable Actions: publishing is the owner's step. "Run workflow"
   appears only once the file is on the default branch.
3. Publish the draft.
4. Signing certificate, or releasing unsigned: a purchase.
5. The package's maintainer address is the placeholder `noreply@keyrx.invalid`.
6. The first run on the Dell (list above).

## Old files this line replaces at stage 7 (not deleted)

- Workflows: `release.yml`, `build-installer.yml` (see 1 above: sooner),
  `ci.yml.disabled`, `cli-tests.yml.disabled`, `e2e-auto.yml`, `ui-tests.yml`,
  `wasm.yml`.
- `keyrx-installer.iss`, `scripts/build.sh`, `package.sh`, `sync-version.sh`,
  `build_installer.ps1`, `build_msi_wrapper.ps1`, `build_windows_installer.ps1`,
  `build_windows_simple.ps1`, `scripts/installer/`, `scripts/nsis/`,
  `scripts/wix/`, `scripts/install.sh`.
