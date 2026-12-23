# Build

All commands below run on Arch Linux. `cargo build`, `cargo test` and the lint command also run on Windows.

## Prerequisites

| Tool | Version | Install |
|---|---|---|
| Rust toolchain | stable, 1.95+ | https://rustup.rs |
| Windows only: Visual Studio Build Tools | "Desktop development with C++" workload | https://visualstudio.microsoft.com/downloads/ |
| Arch only: system packages | current | `sudo pacman -S --needed base-devel wayland libxkbcommon mesa` |

On Linux, the dialogs for picking and saving images need an `xdg-desktop-portal` backend for the desktop in use, or `zenity`. Without either, they don't open.

## Setup

```bash
git clone https://github.com/Arik-Ahnaf/Castiel.git
cd Castiel
```

The app needs no environment variables. `.env` holds `GITHUB_PAT` for repository access only; keep it out of git.

If the Lovelo font file is in `assets/fonts/`, which git ignores, it is built into the app. Otherwise the app uses Lovelo when it is installed on the system. Without either, it uses egui's built-in font. Never commit the font file; see [PACKAGING.md](PACKAGING.md#open-decisions).

## Run in Development

```bash
cargo run
```

The editor starts empty. To open it with the sample meme from the design:

```bash
cargo run -- --demo
```

Closing the window only hides the app. Choose "Quit" in its tray menu before running a new build; otherwise the running copy shows its window, and the new one ends.

When the shortcut is turned on in the settings, Linux desktops ask to allow it. The desktop only knows the app's name when `packaging/linux/castiel.desktop` is in `~/.local/share/applications/` and `castiel` is in the `PATH`.

## Checks

| Check | Command |
|---|---|
| Format | `cargo fmt --check` |
| Lint | `cargo clippy --all-targets -- -D warnings` |
| Test | `cargo test` |
| Compare an exported image with the preview, and render the screens to `target/screens/` for comparison with the design (needs a graphics driver and Lovelo) | `cargo test --test screens -- --ignored` |

To try file drop on a Wayland desktop, run the app through XWayland: `WAYLAND_DISPLAY= cargo run`.

To see the update dialog with the example from the design, run `cargo run -- --demo-update`. Otherwise the app checks for updates once at startup, unless "Auto update" is turned off in the settings.

Settings are saved to `castiel-settings.json` in the project folder, which git ignores. Delete the file while the app isn't running to go back to the defaults.

### Acceptance tests

Run these after each stage, as far as the stage covers them. Automate what you can; clipboard, drop, and dialog checks need a real Windows or Wayland desktop.

- Preview and export match for text outline, rotation, opacity, and layer order.
- Paste and file drop work on Windows; paste and a file picker work on Wayland.
- Layer operations and undo/redo restore the exact previous state.
- Hidden layers are not exported; locked layers cannot be moved.
- Cancelling the save dialog changes nothing; read-only folders show an error.
- Copied images paste correctly into other apps on both systems.
- Version 2: providers handle offline, timeout, rate limit, bad key, and empty results.
- Corrupt, huge, and transparent images do not crash the app.
- Settings persist after restart; a corrupt settings file falls back to defaults.
- The updater rejects a bad signature and recovers from an interrupted download.

## Release Build

```bash
cargo build --release
```

Output: `target/release/castiel` on Linux, `target\release\castiel.exe` on Windows.

## Building for Another Platform

Development happens on Linux, but Windows is the main target. Make Windows release builds natively on a GitHub Actions Windows runner, not by cross-compiling. Test Windows behavior on a real Windows machine or VM.

For installers, bundles, and releases, see [PACKAGING.md](PACKAGING.md).
