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
- **Update signature:** scheme and key storage. An Ed25519 scheme such as minisign is suggested, with the public key built into the app and the private key in a GitHub Actions secret.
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

Every file the updater can download needs a signature published beside it. The updater must verify it before applying anything. Never store the private key in the repository or in `.env`.

## Verify the Package

1. Install or run each package on a clean machine or VM: Windows, Arch with Wayland, and one other Linux distribution for the AppImage.
2. Launch the app, confirm the version, then paste an image, export it, and copy it.
3. Update from the previous release. Confirm that the app asks first, rejects a bad signature, and recovers from an interrupted download.
4. On Arch, confirm the update went through `pacman` with `pacman -Qo /usr/bin/castiel`.
5. Uninstall cleanly.

## Distribution

Attach the packages and their signatures to a [GitHub Release](https://github.com/Arik-Ahnaf/Castiel/releases). The updater reads releases from there. Publish only when the project owner asks.
