# Build

The repository has no code yet. Every cargo command below is **planned**: it works once `Cargo.toml` exists, and none has been run for this project.

## Prerequisites

| Tool | Version | Install |
|---|---|---|
| Rust toolchain | stable, 1.95+ | https://rustup.rs |
| Windows only: Visual Studio Build Tools | "Desktop development with C++" workload | https://visualstudio.microsoft.com/downloads/ |
| Arch only: system packages | current | `sudo pacman -S --needed base-devel wayland libxkbcommon mesa` |

On Linux, native file dialogs may also need an `xdg-desktop-portal` backend for the desktop in use. Confirm the package list on the first build and correct it here.

## Setup

```bash
git clone https://github.com/Arik-Ahnaf/Castiel.git
cd Castiel
```

The app needs no environment variables. `.env` holds `GITHUB_PAT` for repository access only; keep it out of git. Users enter the Giphy key in the app's settings.

## Run in Development

```bash
cargo run
```

## Checks

| Check | Command |
|---|---|
| Format | `cargo fmt --check` |
| Lint | `cargo clippy --all-targets -- -D warnings` |
| Test | `cargo test` |

### Acceptance tests

Run these after each stage, as far as the stage covers them. Automate what you can; clipboard, drop, and dialog checks need a real Windows or Wayland desktop.

- Preview and export match for text outline, rotation, opacity, and layer order.
- Paste and file drop work on Windows; paste and a file picker work on Wayland.
- Layer operations and undo/redo restore the exact previous state.
- Hidden layers are not exported; locked layers cannot be moved.
- Cancelling the save dialog changes nothing; read-only folders show an error.
- Copied images paste correctly into other apps on both systems.
- Providers handle offline, timeout, rate limit, bad key, and empty results.
- Corrupt, huge, and transparent images do not crash the app.
- Settings persist after restart; a corrupt settings file falls back to defaults.
- The updater rejects a bad signature and recovers from an interrupted download.

## Release Build

```bash
cargo build --release
```

Output, assuming the crate is named `castiel`: `target/release/castiel` on Linux, `target\release\castiel.exe` on Windows.

## Building for Another Platform

Development happens on Linux, but Windows is the main target. Make Windows release builds natively on a GitHub Actions Windows runner, not by cross-compiling. Test Windows behavior on a real Windows machine or VM.

For installers, bundles, and releases, see [PACKAGING.md](PACKAGING.md).
