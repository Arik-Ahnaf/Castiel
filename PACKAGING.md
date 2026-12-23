# Packaging

Only the Windows installer is built so far.

## Formats

| Target | Format | Tool | Status |
|---|---|---|---|
| Windows 11 x64 | Installer | NSIS, [castiel.nsi](packaging/windows/castiel.nsi) | Works |
| Arch Linux x64 | `.pkg.tar.zst` | `makepkg` with a `PKGBUILD` | Planned |
| Linux x64 | AppImage | Undecided: `linuxdeploy` or `appimagetool` | Planned |

All three are built by GitHub Actions. Only the [Windows workflow](.github/workflows/windows.yml) exists yet.

## Open Decisions

- **Windows code signing:** whether to buy a certificate. Unsigned installers can trigger SmartScreen warnings. This is separate from the update signature.
- **Lovelo font files:** Fontfabric's [free font license](https://www.fontfabric.com/fontfabric-commercial-eula-for-free-fonts/) allows embedding in software but prohibits redistributing the fonts themselves. Committing the font file to this public repository may count as redistribution. The app therefore gets the font at build time: CI takes it from the `LOVELO_FONT` secret, an `xz` file in base64. The project owner handles the license before the first release. The MIT license does not cover the font.

## Bundled Fonts

The fonts in `assets/fonts/open` are built into the app under the SIL Open Font License. Every package must include their license, `assets/fonts/open/OFL.txt`. The Windows installer adds it as `FONT-LICENSES.txt`. Keep the font files unchanged, and add the copyright line of any new font to that file.

## Before You Package

1. Make a release build as described in [BUILD.md](BUILD.md#release-build).
2. Bump the version in `Cargo.toml`, and keep `pkgver` in the `PKGBUILD` equal to it.
3. Build the AppImage on the oldest Linux runner that works, since it will not run on systems with an older glibc than the build machine.

## Package

### Windows

Builds only run when asked for. To build an installer without a release, start the workflow with `gh workflow run windows.yml --ref <branch>` and download it from the run; this works once the workflow is on `main`. For a release, push a tag with the version in `Cargo.toml`, such as `v0.1.0`. This adds `castiel-<version>-windows-x64-setup.exe` to a draft GitHub Release, which the project owner publishes.

To build it by hand on Windows, with NSIS installed:

```bash
cargo build --release
makensis -DVERSION=<version> packaging/windows/castiel.nsi
```

The installer needs no administrator, because it installs to `%LOCALAPPDATA%\Programs\Castiel`. With `/S` it shows no windows and waits up to 30 seconds for the app to close; adding `/RELAUNCH` starts the app afterwards. It exits with 2 if the app was still running, and 3 before Windows 11.

To replace the font in CI: `xz -9e -c Lovelo-Black.ttf | base64 -w0 | gh secret set LOVELO_FONT`.

### Arch

Planned, once a `PKGBUILD` exists, on Arch or in an Arch container and not as root:

```bash
makepkg -f
```

Output: `castiel-<version>-<release>-x86_64.pkg.tar.zst`

Add the AppImage commands here when its tool is chosen.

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
