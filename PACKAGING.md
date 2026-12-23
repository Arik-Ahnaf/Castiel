# Packaging

Nothing here is built yet. Packaging is the last stage, after settings.

## Formats

| Target | Format | Tool | Status |
|---|---|---|---|
| Windows x64 | Installer | Undecided (see below) | Planned |
| Arch Linux x64 | `.pkg.tar.zst` | `makepkg` with a `PKGBUILD` | Planned |
| Linux x64 | AppImage | Undecided: `linuxdeploy` or `appimagetool` | Planned |

All three are built by GitHub Actions. The workflow does not exist yet.

## Open Decisions

- **Windows installer tool:** Inno Setup (suggested), NSIS, or WiX (MSI). It must support unattended upgrades, because the updater runs the new installer.
- **Update signature key:** the updater verifies [minisign](https://jedisct1.github.io/minisign/) signatures, but no key exists yet. Its public key goes in `PUBLIC_KEY` in `src/update/mod.rs`. Where to keep the private key is undecided; a GitHub Actions secret is suggested. Until then the updater only opens the release's page.
- **Windows code signing:** whether to buy a certificate. Unsigned installers can trigger SmartScreen warnings. This is separate from the update signature.
- **Lovelo font files:** Fontfabric's [free font license](https://www.fontfabric.com/fontfabric-commercial-eula-for-free-fonts/) allows embedding in software but prohibits redistributing the fonts themselves. Committing the font file to this public repository may count as redistribution. Confirm with Fontfabric, or have CI supply the file, before committing it. The MIT license does not cover the font.
- **Minimum Windows version.**

## Before You Package

1. Make a release build as described in [BUILD.md](BUILD.md#release-build).
2. Bump the version in `Cargo.toml`, and keep `pkgver` in the `PKGBUILD` equal to it.
3. Build the AppImage on the oldest Linux runner that works, since it will not run on systems with an older glibc than the build machine.

## Package

Planned, once a `PKGBUILD` exists, on Arch or in an Arch container and not as root:

```bash
makepkg -f
```

Output: `castiel-<version>-<release>-x86_64.pkg.tar.zst`

Add the Windows and AppImage commands here when their tools are chosen.

## Signing

Every file the updater can download needs a minisign signature published beside it, named like the file plus `.minisig`. Its trusted comment must contain `file:<file name>`, which `minisign` adds by default. The updater verifies both before applying anything, and ignores files without a signature.

The updater reads the latest release that is neither a draft nor a prerelease, with a tag such as `v1.1.0`. It looks for these files:

| Installed as | File |
|---|---|
| Windows installer | `castiel-<version>-windows-x64-setup.exe`, run with `/S /RELAUNCH` |
| AppImage | `castiel-<version>-x86_64.AppImage` |
| Arch package | `castiel-<version>-<release>-x86_64.pkg.tar.zst` |

Copies installed any other way only get a link to the release. Never store the private key in the repository or in `.env`.

## Verify the Package

1. Install or run each package on a clean machine or VM: Windows, Arch with Wayland, and one other Linux distribution for the AppImage.
2. Launch the app, confirm the version, then paste an image, export it, and copy it.
3. Update from the previous release. Confirm that the app asks first, rejects a bad signature, and recovers from an interrupted download.
4. On Arch, confirm the update went through `pacman` with `pacman -Qo /usr/bin/castiel`.
5. Uninstall cleanly.

## Distribution

Attach the packages and their signatures to a [GitHub Release](https://github.com/Arik-Ahnaf/Castiel/releases). The updater reads releases from there. Publish only when the project owner asks.
