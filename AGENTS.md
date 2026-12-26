# Castiel

## General Description

Castiel is an open-source (MIT) desktop meme maker. Users paste, drop, or browse for an image, add text and image layers, then save or copy the result. It should stay lightweight and fast. Version 1 has no stickers, no project files, and no browsing of meme APIs, which comes in version 2.

## Target OS / Browser

| Target | Minimum version | Architecture | Notes |
|---|---|---|---|
| Windows | 11 | x64 | Primary target |
| Arch Linux, Wayland | Rolling | x64 | Second target; also ships as an AppImage |

## Tech Stack

`Cargo.toml` is the source of truth for versions. "Suggested" crates were not chosen by the project owner and are not in use yet.

| Area | Choice | Version |
|---|---|---|
| Language | Rust, 2024 edition | stable, 1.95+ (eframe 0.38.1 requires 1.95) |
| Framework / UI | egui / eframe, with the glow (OpenGL) renderer | 0.38.1 |
| Windowing | winit, through eframe | 0.30.13 |
| Build tool | cargo | bundled with Rust |
| Testing | `cargo test`, with egui_kittest for the UI | 0.38.1 |
| File dialogs | rfd | 0.18.0 |
| Clipboard | arboard | 3.7.0 |
| Tray icon and shortcut | ksni and zbus (XDG portal) on Linux; tray-icon and global-hotkey on Windows | 0.3.9, 5.19; 0.29, 0.11 |
| OS keychain (version 2) | keyring (suggested) | 4.2.0 |
| HTTP client | ureq with rustls, on background threads; no async runtime | 3.6.0 |
| Update signatures | minisign-verify | 0.3.2 |
| CI and releases | GitHub Actions, GitHub Releases | |

## Important Behaviors

**Process**
- The design is the source of truth for visuals. Read it through the figcraft MCP before writing UI code, and compare each finished screen against it.
- These requirements override the design: no stickers (the design has a sticker layer), Lovelo as the default caption font (the settings screens show Impact), a Copy button beside Export (not drawn), memegen.link in place of Reddit, and main alignment buttons that start as center and then show the last used alignment (the design shows justify and align left).
- Build in this order: editor, export, settings, packaging and updater. Browse follows in version 2. Run the [tests](BUILD.md#acceptance-tests) after each stage.

**Architecture**
- One Rust renderer produces both preview and export, so they always match.
- Networking runs on background threads, never on the UI thread. Thumbnails use a disk cache.
- Settings live in `castiel-settings.json` beside the program, or in the project folder when built from source. Where that folder is read-only or shared (Arch package, AppImage), the file is in `castiel/` in the OS config directory. API keys live in the OS keychain only.

**Windows and background** (`src/background/`, `src/window.rs`)
- The main window has no OS title bar. Its empty parts drag it, and its edges resize it. The settings window has one.
- The app keeps running with a tray icon. The tray icon, starting the app again, or the shortcut shows the window. Only "Quit" in the tray menu, or "Exit" in the File menu (Ctrl+Q), ends the app.
- The shortcut is off until the user turns it on in the settings, where they can also record another one than Ctrl+Alt+M. It is set in the system through the desktop portal or `RegisterHotKey`, and freed when it is turned off or changed.
- Esc, or a click outside the app's windows, hides it. Esc first goes to an open menu, text field, tool, or the settings window. The app stays visible while a file dialog is open or an update is running.
- The pin button keeps the window open when the user clicks outside it. Esc still hides it. A pinned window stays above others, except on Wayland, where apps can't ask for that: there, showing a covered window closes it and opens a new one in front. The pin lasts until the app ends, and is not saved.
- Unfinished work stays in memory while the app runs. It is not saved to disk.
- Wayland can't hide windows, so on Linux the window closes and a new one opens later, while `App` outlives both. The desktop decides where the new one appears.
- If nothing could show a hidden window again, such as without D-Bus on Linux, closing it ends the app.

**Editor**
- The main window is resizable, at least 500x500, with panels docked to the edges.
- The first image sets the canvas size; later images become new layers.
- Layers can be selected, moved, rotated, reordered, hidden, locked, duplicated, and deleted.
- The select tool (`V`) selects and moves elements. The arrows tool (`R`) resizes the selected element. The text tool (`T`) adds a text box where the canvas is clicked. The shape tool (`S`) draws circles, rectangles, triangles, and stars until another tool is picked or Esc is pressed.
- The top toolbar changes with the selected layer type (text, image, or shape).
- Crop uses drag handles; Enter applies, Esc cancels.
- Undo is Ctrl+Z, redo is Ctrl+Shift+Z or Ctrl+Y.
- Lovelo is the default font for UI and captions. System fonts are also listed, and one is used when a glyph is missing.
- GIFs import as their first frame, but the data model must allow frames later.
- winit 0.30 has no file drop on native Wayland, and egui-winit 0.38.1 still depends on winit 0.30. Show a file picker there and do not fork winit. Recheck when upgrading egui: `cargo tree -i winit`.

**Export**
- Export opens the OS save dialog, starting in the save folder and format from settings.
- A Copy button beside Export copies the final image to the clipboard.
- Output is always at full canvas resolution, never preview resolution.

**Browse** (version 2, not part of version 1)
- ImgFlip: free `get_memes`, filtered locally.
- justmeme.wtf: public API at `/api/v1`, 60 requests per minute, show attribution.
- Giphy: the user's own key, entered in a settings field that is added with this feature, 100 calls per hour, show "Powered By GIPHY".
- memegen.link replaces the Reddit tab shown in the design.
- Add puts the image in the editor. One failing provider must not affect the others.

**Settings**
- Settings is a separate window using the scrolling layout, "Settings Page Var 1".
- Themes are the design palette and a dark version of it.

**Auto update** (all builds, controlled by the toggle)
- Check GitHub Releases, ask before installing, and verify a signature before applying.
- Windows runs the new installer. The AppImage replaces its own file and restarts.
- The Arch package is downloaded, then installed with `pkexec pacman -U`. Never overwrite files owned by pacman.

**Secrets**
- `.env` holds `GITHUB_PAT` for repository access. Never commit it, print it, or ship it in a build. It is listed in `.gitignore`; keep it there.

## When to Use the Other Docs

| Read this | When you are |
|---|---|
| [BUILD.md](BUILD.md) | Setting up the environment, running the app, running checks or tests, or making a build |
| [PACKAGING.md](PACKAGING.md) | Producing an installer or bundle, signing, or preparing a release or deployment |
| [TRACKER.md](TRACKER.md) | Almost never. Only to investigate a regression, understand why a past change was made, or answer a question about project history. Search it (for example with `grep -n "keyword" TRACKER.md`); do not read it top to bottom. |

## Project Links

| Resource | Link | Use it for |
|---|---|---|
| Repository | https://github.com/Arik-Ahnaf/Castiel | Source, issues, pull requests, releases |
| Design | `Meme-Maker.figcraft`, open in figcraft (not in the repository) | UI layouts, components, and colors |
| justmeme.wtf API | https://justmeme.wtf/api-docs | Endpoints, limits, attribution |
| ImgFlip API | https://imgflip.com/api | `get_memes` |
| Lovelo license | https://www.fontfabric.com/fontfabric-commercial-eula-for-free-fonts/ | See the open decision in [PACKAGING.md](PACKAGING.md#open-decisions) |

## Rules for These Documents

1. **Read only what the task needs.** Read BUILD.md or PACKAGING.md only when the task involves building or packaging.
2. **Do not read TRACKER.md routinely.** Open it only when history is truly necessary, and search for the relevant entries rather than reading the whole file. Tracker entries describe the past; check the current code before trusting them.
3. **Log every major implementation in TRACKER.md.** After completing a major feature, fix, refactor, or infrastructure change, append one entry to the end of TRACKER.md in the format described at its top. Get the timestamp from the system (`date '+%Y-%m-%d %H:%M %Z'`); never guess it. You can append without reading the file, for example with `cat >> TRACKER.md <<'EOF'`. Small edits, typo fixes, and work in progress do not get entries.
4. **Leave AGENTS.md, BUILD.md, and PACKAGING.md alone unless they are stale.** Edit them only when what they say is no longer true, such as a changed command, a new dependency, a new target, or a moved link. Fix the stale part only. Never add progress notes, achievements, or feature write-ups to them; that history belongs in TRACKER.md.
