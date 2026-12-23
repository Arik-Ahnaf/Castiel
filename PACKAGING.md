# Packaging

## Formats

| Target | Format | Tool | Status |
|---|---|---|---|
| Windows 11 x64 | Installer | NSIS, [castiel.nsi](packaging/windows/castiel.nsi) | Works |
| Arch Linux x64 | `.pkg.tar.zst` | `makepkg`, [PKGBUILD](packaging/linux/PKGBUILD) | Works |
| Linux x64 | AppImage | `appimagetool`, [build.sh](packaging/linux/build.sh) | Works |

GitHub Actions builds the Windows installer with the [Windows workflow](.github/workflows/windows.yml). The Linux packages are built by hand so far, into `dist/`, which git ignores.

## Open Decisions

- **Windows code signing:** whether to buy a certificate. Unsigned installers can trigger SmartScreen warnings. This is separate from the update signature.
- **Lovelo font files:** Fontfabric's [free font license](https://www.fontfabric.com/fontfabric-commercial-eula-for-free-fonts/) allows embedding in software but prohibits redistributing the fonts themselves. Committing the font file to this public repository may count as redistribution. The app therefore gets the font at build time: CI takes it from the `LOVELO_FONT` secret, an `xz` file in base64. The project owner handles the license before the first release. The MIT license does not cover the font.

## Bundled Fonts

The fonts in `assets/fonts/open` are built into the app under the SIL Open Font License. Every package must include their license, `assets/fonts/open/OFL.txt`. The Windows installer adds it as `FONT-LICENSES.txt`. Keep the font files unchanged, and add the copyright line of any new font to that file.

## Before You Package

1. Make a release build as described in [BUILD.md](BUILD.md#release-build).
2. Bump the version in `Cargo.toml`, and keep `pkgver` in the `PKGBUILD` equal to it.
3. For the Linux packages, put `Lovelo-Black.ttf` in `assets/fonts/`. Without it, they use egui's built-in font.

## Package

### Windows

Builds only run when asked for. To build an installer without a release, start the workflow with `gh workflow run windows.yml --ref <branch>` and download it from the run; this works once the workflow is on `main`. For a release, push a tag with the version in `Cargo.toml`, such as `v0.1.0`. This adds `castiel-<version>-windows-x64-setup.exe` to a draft GitHub Release, which the project owner publishes.

To build it by hand on Windows, with NSIS installed:

```bash
cargo build --release
makensis "-DVERSION=<version>" packaging/windows/castiel.nsi
```

The installer needs no administrator, because it installs to `%LOCALAPPDATA%\Programs\Castiel`. With `/S` it shows no windows and waits up to 30 seconds for the app to close; adding `/RELAUNCH` starts the app afterwards. It exits with 2 if the app was still running, and 3 before Windows 11.

To replace the font in CI: `xz -9e -c Lovelo-Black.ttf | base64 -w0 | gh secret set LOVELO_FONT`.

### Arch and AppImage

On Arch, not as root:

```bash
packaging/linux/build.sh
```

Add `arch` or `appimage` to build only one of them. Output in `dist/`: `castiel-<version>-<release>-x86_64.pkg.tar.zst` and `castiel-<version>-x86_64.AppImage`. Neither is signed.

- **Arch package:** `makepkg` packages the current checkout. If Rust isn't installed through pacman, the script skips makepkg's dependency check.
- **AppImage:** needs Docker. An AppImage doesn't run with an older glibc than it was built with, so it is compiled in an Ubuntu 22.04 container (glibc 2.35) with the Rust toolchain of the host. The script downloads fixed versions of `appimagetool` and the AppImage runtime, and checks their SHA-256 sums. The graphics, Wayland, X11, and fontconfig libraries come from the user's system.

## Signing

Every file the updater can download needs a minisign signature published beside it, named like the file plus `.minisig`. Its trusted comment must contain `file:<file name>`, which `minisign` adds by default. The updater verifies both before applying anything, and ignores files without a signature.

The updater reads the latest release that is neither a draft nor a prerelease, with a tag such as `v1.1.0`. It looks for these files:

| Installed as | File |
|---|---|
| Windows installer | `castiel-<version>-windows-x64-setup.exe`, run with `/S /RELAUNCH` |
| AppImage | `castiel-<version>-x86_64.AppImage` |
| Arch package | `castiel-<version>-<release>-x86_64.pkg.tar.zst` |

Copies installed any other way only get a link to the release. The public key is `PUBLIC_KEY` in `src/update/mod.rs`. The Windows workflow signs the installer with the `MINISIGN_SECRET_KEY` secret, using `rsign2`. Never store the private key in the repository or in `.env`. The project owner keeps a backup in `~/.minisign/castiel.key`. If both copies are lost, installed versions can no longer update themselves.

## Verify the Package

1. Install or run each package on a clean machine or VM: Windows, Arch with Wayland, and one other Linux distribution for the AppImage.
2. Launch the app, confirm the version, then paste an image, export it, and copy it.
3. Update from the previous release. Confirm that the app asks first, rejects a bad signature, and recovers from an interrupted download.
4. On Arch, confirm the update went through `pacman` with `pacman -Qo /usr/bin/castiel`.
5. Uninstall cleanly.

## Distribution

Attach the packages and their signatures to a [GitHub Release](https://github.com/Arik-Ahnaf/Castiel/releases). The updater reads releases from there. Publish only when the project owner asks.
