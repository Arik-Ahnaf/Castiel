# Tracker

> **Agents: do not read this file unless it is truly necessary.** It is a write-mostly history log. Open it only to investigate a regression, understand why a past change was made, or answer a question about project history, and then search for what you need (`grep -n "keyword" TRACKER.md`) instead of reading it top to bottom.
>
> **Writing:** after each major implementation (feature, significant fix, refactor, dependency or infrastructure change), append one entry at the **end** of this file. Take the timestamp from `date '+%Y-%m-%d %H:%M %Z'`. Never edit or reorder past entries.

<!-- Entry format. Keep the "Files" line short: main paths only. Omit "Limitations" when there are none.

## YYYY-MM-DD HH:MM TZ — Short title of what was implemented
- **What:** What changed and why, in one to three sentences.
- **Files:** Main files or modules touched.
- **Verified:** Checks actually run and their results, or "not verified".
- **Limitations:** Known gaps or follow-ups, if any.
-->

## 2026-12-22 08:52 UTC — Project documentation initialized
- **What:** Created AGENTS.md, BUILD.md, PACKAGING.md, and TRACKER.md for a new project.
- **Files:** AGENTS.md, BUILD.md, PACKAGING.md, TRACKER.md
- **Verified:** Documentation only; build and packaging commands not run. Crate versions and the egui-winit dependency on winit 0.30 checked on crates.io.
- **Limitations:** Open decisions are listed in PACKAGING.md: Windows installer tool, update signature scheme, Windows code signing, Lovelo font distribution, and minimum Windows version.

## 2026-12-22 16:37 +06 — Editor and settings UI
- **What:** Created the egui app with the editor page, the settings window, reusable components, and pastel and dark themes. The palette from the design is in `themes/palette.json`, and theme files map roles to it. Layers can be selected, moved, resized, rotated, reordered, hidden, locked, duplicated, and deleted in memory.
- **Files:** src/, src/components/, src/editor/, src/settings.rs, themes/, assets/icons/, tests/screens.rs
- **Verified:** `cargo test`, clippy, and fmt pass. The empty editor, text editor, minimized layers, and settings screens were compared with the design through figcraft. The app was launched on Arch with KDE Wayland; not run on Windows.
- **Limitations:** Loading images, export, copy, crop, replace image, undo, snapping, browse, and saving settings are not implemented. The preview draws text with egui, not the shared renderer that export will need, so outlines of transparent text look too solid. Lovelo is loaded from the system, not bundled. The dark palette is not from the design.

## 2026-12-23 08:00 +06 — Select tool and click-to-place text
- **What:** Added a select tool to the tools panel for selecting and moving layers. The text tool (button or `T`) now shows the I-beam icon as the cursor and adds the text box centered where the canvas is clicked, then returns to the select tool. Esc leaves the text tool. Added the pointer and I-beam icons.
- **Files:** src/editor/, src/icons.rs, assets/icons/, tests/screens.rs
- **Verified:** `cargo test`, clippy, and fmt pass, and the rendered screens were checked. The cursor was not tried on a real desktop, and the design was not compared because figcraft was unavailable.

## 2026-12-23 08:36 +06 — Color picker from the design
- **What:** Replaced egui's color picker with the design's Color-Picker component: number format switch, copy button, RGB values, hex code field, preview, saturation and brightness area, and hue slider. The hex field takes six or three digits and applies them while typing.
- **Files:** src/components/color_picker.rs, src/components/color_button.rs, assets/icons/tag.svg, tests/screens.rs
- **Verified:** `cargo test`, clippy, and fmt pass. The rendered picker was compared with the design through figcraft. Not tried in a live window or on Windows.
- **Limitations:** Lovelo has no `#`, so the hex field uses the built-in font's, painted twice to make it bolder.

## 2026-12-23 08:43 +06 — Arrow keys move the selected layer
- **What:** Arrow keys move the selected layer by 1 canvas pixel, or 10 with Shift. Locked and hidden layers stay put, and the keys keep their usual meaning while a text or number field is in use.
- **Files:** src/editor/mod.rs, src/editor/document.rs, tests/screens.rs
- **Verified:** `cargo test`, clippy, and fmt pass. Not tried in a live window or on Windows.

## 2026-12-23 09:10 +06 — Alignment menus in the text toolbar
- **What:** Reworked the text toolbar to the updated design. Text alignment is now a justify button with a menu for left, center, and right, and text boxes can be aligned with the canvas through an align-left button with a menu for the other five. Added justified text and the `split_button` component.
- **Files:** src/editor/toolbar.rs, src/editor/document.rs, src/editor/canvas.rs, src/components/split_button.rs, src/components/icon_button.rs, tests/screens.rs
- **Verified:** `cargo test`, clippy, and fmt pass. The rendered toolbar and both open menus were compared with the design through figcraft. Not tried in a live window or on Windows.
- **Limitations:** The design does not say what the main text alignment button does; justify was chosen from its icon. Justified text is shown left-aligned while it is being typed.

## 2026-12-23 09:15 +06 — Alignment buttons remember the last choice
- **What:** The two main alignment buttons in the text toolbar start as center and then show the alignment used last, on any layer, until the app closes. Their menus hold the remaining options, so justify moved into the text menu.
- **Files:** src/editor/toolbar.rs, src/editor/mod.rs, src/editor/document.rs, tests/screens.rs
- **Verified:** `cargo test`, clippy, and fmt pass, and the rendered toolbar was checked. Not tried in a live window or on Windows.

## 2026-12-23 09:34 +06 — Text boxes fit their text
- **What:** The height of a text box now follows its text, for typed and wrapped lines, while typing, and when the font, size, or width changes. The top left corner stays in place. Before, the height never changed and extra lines spilled out of the box.
- **Files:** src/editor/canvas.rs, src/editor/document.rs, tests/screens.rs
- **Verified:** `cargo test`, clippy, and fmt pass, and the rendered screens were checked. Not tried in a live window or on Windows; the design was not compared because figcraft was unavailable.
- **Limitations:** Text near the bottom of the canvas can grow past its edge, where it is cut off.

## 2026-12-23 10:59 +06 — Copy and Export
- **What:** Copy puts the finished image on the clipboard. Export opens the system's save dialog, in the folder and format from the settings, and saves PNG, JPG, or lossless WebP. Preview and export share the painting code; for export, a small software rasterizer draws the same egui triangles at full canvas size on another thread. Text now breaks its lines in the same places at every zoom level, and justified lines stretch between words instead of partly between letters.
- **Files:** src/export.rs, src/editor/render.rs, src/editor/raster.rs, src/editor/canvas.rs, src/app.rs, tests/screens.rs
- **Verified:** `cargo test`, clippy, and fmt pass. An ignored test compares the export with the preview pixel by pixel. In a separate KDE Wayland session, Copy was read back with `wl-paste`, and Export was saved and canceled through the real dialog. Not tried on Windows.
- **Limitations:** Transparent parts of a meme become white, as in the preview. The settings still last only until the app closes.

## 2026-12-23 11:58 +06 — Adding images by picking, pasting, and dropping
- **What:** Clicking the empty canvas opens the system's file dialog. Ctrl+V adds a copied image or copied image files, and files can be dropped on the window. PNG, JPG, WebP, and GIF (first frame) are read on other threads. The first image sets the canvas size; later ones become layers, made smaller if they don't fit. Deleting the last layer empties the canvas again. Images keep half-size copies of themselves, so that they look smooth when shown small and never exceed the graphics card's limit. The message line moved out of the exporter.
- **Files:** src/import.rs, src/message.rs, src/editor/picture.rs, src/editor/document.rs, src/editor/render.rs, src/editor/mod.rs, src/app.rs, src/export.rs, tests/screens.rs
- **Verified:** `cargo test` with the ignored tests, clippy, and fmt pass. In a separate KDE Wayland session: picking, pasting an image, and pasting a file copied in Dolphin. Dropping from Dolphin was tried through XWayland. On a GitHub Actions Windows runner, the tests and clippy pass, and dropping files, pasting an image, and pasting a copied file work; the picker opens and returns the chosen path. The design was not compared because figcraft was unavailable.
- **Limitations:** Files can't be dropped on native Wayland, because winit 0.30 doesn't support it; the empty canvas says "Paste or click to add" there. Images over 100 megapixels or 16384 pixels on a side are refused.

## 2026-12-23 12:42 +06 — Windows installer
- **What:** GitHub Actions builds an NSIS installer for Windows 11. It installs for the current user without an administrator, adds a Start menu shortcut and an uninstaller, and supports silent updates (`/S`, `/RELAUNCH`). A version tag puts it in a draft release. Lovelo is built into the app when its file is in `assets/fonts`; CI gets it from a secret. The C++ runtime is linked statically, because Windows doesn't include it.
- **Files:** packaging/windows/castiel.nsi, .github/workflows/windows.yml, .cargo/config.toml, build.rs, src/fonts.rs
- **Verified:** On a Windows runner with software OpenGL: installing by hand and silently, starting from the shortcut, the message shown while the app is running, and a silent update with a restart. `cargo test` passes with and without the font built in. Not tried on a Windows 11 PC, and the draft release step has not run yet.
- **Limitations:** The installer isn't signed, so SmartScreen may warn about it.

## 2026-12-23 12:44 +06 — Update check and dialog
- **What:** At startup, the app asks GitHub for the latest stable release and offers it in the design's update dialog, with release notes and "Skip this version". Updates are downloaded to memory, checked against a minisign signature that also covers the file name, and installed: the Windows installer runs silently, an AppImage replaces its own file, and an Arch package goes through `pkexec pacman -U`. The app asks again before closing with a meme open. The "Auto update" setting and the skipped version are saved. Added the checkbox component and an outlined button.
- **Files:** src/update/, src/components/checkbox.rs, src/components/button.rs, src/app.rs, src/main.rs, assets/icons/, tests/screens.rs
- **Verified:** `cargo test`, clippy, and fmt pass. A test finds, downloads, verifies, and installs an AppImage from a local server; others cover bad signatures, interrupted downloads, and older versions. The check and a download were tried with GitHub's real servers. On a GitHub Actions Windows runner, the tests, clippy, and the release build pass. The dialog was compared with measurements read from the design file, because figcraft was unavailable.
- **Limitations:** No signing key exists yet, so the app only opens the release's page in the browser. Updating the installed Windows app and the Arch package was not tried. The design has no states for downloading, installing, and errors; these were added in the same style.

## 2026-12-23 13:27 +06 — App logo
- **What:** The logo is the icon of the program, its windows, the installer, and the uninstaller. The Windows workflow no longer runs for pull requests, only by hand or for a version tag.
- **Files:** assets/icons/logo.svg, assets/icons/logo.ico, assets/icons/logo.png, build.rs, src/main.rs, packaging/windows/castiel.nsi, .github/workflows/windows.yml
- **Verified:** `cargo test`, clippy, and fmt pass on Linux. No Windows build was made with the icon yet, at the project owner's request.
- **Limitations:** On Wayland the icon comes from a desktop file, which doesn't exist until the Arch package does.

## 2026-12-23 19:00 +06 — Signed updates
- **What:** Created the minisign key pair (Ed25519) for updates. The public key is built into the app, so it can now install updates instead of only linking to them. The release job of the Windows workflow signs the installer with the `MINISIGN_SECRET_KEY` secret and publishes the signature beside it.
- **Files:** src/update/, .github/workflows/windows.yml, PACKAGING.md
- **Verified:** `cargo test`, clippy, and fmt pass on Linux. A test checks a signature made with the real private key against the key in the app. The signing commands from the workflow were run locally on a stand-in file.
- **Limitations:** The workflow's release job has not run yet, because it needs a version tag, and no update was installed from a real release.

## 2026-12-23 19:45 +06 — Floating windows, tray icon, and shortcut
- **What:** The windows have no OS title bar and are dragged by their empty parts. The app keeps running with a tray icon and is shown by Ctrl+Alt+M, the icon, or starting it again. Esc or a click elsewhere hides it, and unfinished work stays in memory. The app only ends with "Quit" in the tray menu or for an update.
- **Files:** src/background/, src/window.rs, src/app.rs, src/main.rs, src/settings.rs, src/update/, packaging/linux/castiel.desktop, tests/screens.rs
- **Verified:** `cargo test`, clippy, and fmt pass. Hiding, showing, dragging, resizing, the tray menu, the shortcut, the settings window, the Export dialog, and copying were tried in a separate KDE Plasma session on Wayland with simulated input. The Windows code passes clippy for the Windows target, but was never run.
- **Limitations:** On Wayland the window can't return to its old position. The file picker and restarting after an update were not tried with hiding. The shortcut can't be changed in the app.

## 2026-12-23 20:33 +06 — Shortcut setting
- **What:** The shortcut that opens the app is off by default. The Editor section of the settings has the design's switch and recorder for it, and it is only set in the system while the switch is on. It is saved in `castiel/shortcuts.json` in the config directory. The settings window has the OS title bar again, and the text on the empty canvas is centered when the layers panel is minimized.
- **Files:** src/shortcut.rs, src/components/shortcut_recorder.rs, src/settings.rs, src/background/, src/app.rs, src/editor/mod.rs, tests/screens.rs
- **Verified:** `cargo test`, clippy, and fmt pass, and the rendered settings were compared with the design. Allowing, refusing, changing, and turning off the shortcut, and restarting the app, were tried in a separate KDE Plasma session on Wayland with simulated input. The Windows code passes clippy for the Windows target, but was never run.
- **Limitations:** If the user picks other keys in the desktop's own dialog or settings, the app still shows the ones recorded in it.

## 2026-12-23 21:08 +06 — Expander in the editor
- **What:** The editor page has the design's grip in the bottom right corner of the window, which resizes the window when dragged. Its color is the new theme role `grip`.
- **Files:** src/window.rs, src/app.rs, src/theme.rs, themes/, tests/screens.rs
- **Verified:** `cargo test`, clippy, and fmt pass on Linux, and the rendered corner matches the design's position and size in the saved file. A test checks that pressing the grip asks the system to resize the window. Resizing was not tried in a live window or on Windows.
- **Limitations:** The dark theme's grip color is not from the design. `render_screens` ran out of graphics memory partway through on this machine.

## 2026-12-23 21:37 +06 — Common fonts built into the app
- **What:** Windows and Arch share no default fonts, so Anton, Arimo, Bebas Neue, Comic Relief, Cousine, and Tinos are built into the app under the SIL Open Font License. They are in the toolbar's font menu and in both font settings. Dropdown lists are now as wide as their longest option, and a chosen name that is too long ends with an ellipsis.
- **Files:** assets/fonts/open/, src/fonts.rs, src/components/dropdown.rs, src/components/menu.rs, packaging/windows/castiel.nsi, PACKAGING.md, tests/screens.rs
- **Verified:** `cargo test`, clippy, and fmt pass on Linux. A test picks every font in the menu and checks that the exported text differs. The menu and the captions were looked at in rendered screens. The installer change was not built.
- **Limitations:** Adds 1.6 MB of font files to the program. Bold and italic are still drawn by the app, not taken from the fonts.

## 2026-12-23 21:47 +06 — Settings saved to a JSON file
- **What:** All settings are saved to one file, `castiel-settings.json`, and used by the next start. Before, only the shortcut, auto update, and the skipped version were saved, in two files in the config directory. The file is beside the program, or in the project folder when built from source. The Arch package and the AppImage can't have it there, so they use `castiel/` in the config directory. The Windows uninstaller asks whether to delete it.
- **Files:** src/settings_file.rs, src/settings.rs, src/app.rs, src/update/mod.rs, src/shortcut.rs, packaging/windows/castiel.nsi, tests/screens.rs
- **Verified:** `cargo test`, clippy, and fmt pass on Linux. Tests cover saving, starting again with saved settings, missing and bad files, and choosing the folder. The app was not started on a desktop, and the Windows installer change was not built.
- **Limitations:** The two old files are not read; the app was never released, and none existed on the project owner's computer. One invalid value makes the app use the defaults for all settings, with a message.

## 2026-12-23 21:59 +06 — Arch package and AppImage
- **What:** `packaging/linux/build.sh` builds the Arch package with a new `PKGBUILD`, and the AppImage with `appimagetool`, into `dist/`. The AppImage is compiled in an Ubuntu 22.04 container, so that it runs with glibc 2.35 and newer. Both contain Lovelo, the bundled fonts' license, the desktop file, and the icons.
- **Files:** packaging/linux/PKGBUILD, packaging/linux/build.sh, .gitignore, PACKAGING.md
- **Verified:** Both packages were built. Their contents, needed libraries, and built-in font were checked. Both programs start as far as looking for a display, the AppImage in an Ubuntu 22.04 container.
- **Limitations:** Neither was installed or opened on a desktop. They are not signed, and GitHub Actions doesn't build them yet.

## 2026-12-23 22:56 +06 — Version 1.0.0, first native Windows check
- **What:** Set the version to 1.0.0 in `Cargo.toml`, `Cargo.lock`, and the `PKGBUILD`. The app and the NSIS installer were built and run on Windows 11 for the first time, and needed no code changes. The `makensis` command in PACKAGING.md now quotes the version, because PowerShell splits it otherwise.
- **Files:** Cargo.toml, Cargo.lock, packaging/linux/PKGBUILD, PACKAGING.md
- **Verified:** On Windows, all tests (also the ignored ones), clippy, and fmt pass. With 0.1.0, moving, resizing, and hiding the window, copy, paste, export, and saving settings were tried, and the installer installed, updated a running copy, kept the settings, and uninstalled. The 1.0.0 installer was built with Lovelo, but not installed.
- **Limitations:** Clicking the tray icon and its menu, pressing the shortcut, dropping files, and downloading an update were not tried. The installer is unsigned. The Linux packages were not rebuilt.

## 2026-12-24 09:11 +06 — Undo, redo, and tool shortcuts
- **What:** Every change to the layers can be undone with Ctrl+Z and redone with Ctrl+Shift+Z or Ctrl+Y, up to 100 steps. The editor compares the document with the last recorded version after each frame, so new features need no code for undo. A drag, a held arrow key, and typing are one step each. `V` picks the select tool and `R` the resize tool, beside `T` for text; the tooltips show the keys.
- **Files:** src/editor/history.rs, src/editor/mod.rs, src/editor/canvas.rs, src/editor/tools.rs, tests/screens.rs, AGENTS.md
- **Verified:** `cargo test`, clippy, and fmt pass on Linux. Not tried on a desktop or on Windows.
- **Limitations:** There are no buttons or menu entries for undo and redo yet. Deleted images stay in memory while a step can bring them back.

## 2026-12-24 09:29 +06 — Menubar and About window
- **What:** Added the File, Edit, and Help menus from the design, with Ctrl+N, Ctrl+O, Ctrl+E, and Ctrl+Q. Cut, copy, and paste work on the selected layer: the system clipboard gets its text or image, and pasting that brings back the whole layer. "Check for updates" always answers, also for a skipped version or with auto update off. "Keyboard shortcuts" opens the settings at the Editor section, as the design links it. The About window follows the design.
- **Files:** src/menubar.rs, src/about.rs, src/app.rs, src/components/menu.rs, src/editor/mod.rs, src/import.rs, src/update/mod.rs, assets/icons/, tests/screens.rs, AGENTS.md
- **Verified:** `cargo test` (also the ignored screen tests), clippy, and fmt pass on Linux. The three menus and the About window were compared with the design in rendered screens. Not tried on a desktop or with the real clipboard, and the Windows build was not checked.
- **Limitations:** "Save project" is grayed out, because version 1 has no project files.

## 2026-12-24 09:48 +06 — Pin button
- **What:** Added the pin button from the design beside the gear. While it is on, clicking outside the window doesn't hide it; Esc still does. The window and its child windows also ask to stay above others, which Wayland doesn't support. Since a pinned window can be covered there, the tray icon and the shortcut close it and open a new one in front, or ask for attention while a dialog or a child window is open.
- **Files:** src/app.rs, src/main.rs, assets/icons/thumbtack.svg, tests/screens.rs, AGENTS.md
- **Verified:** `cargo test` (also the ignored screen tests), clippy, and fmt pass on Linux. Both states of the button were compared with the design's values in rendered screens. Bringing a covered window to the front was not tried on a desktop, and the Windows build was not checked.
- **Limitations:** The design doesn't say what the pin does. It is off again after the app restarts.

## 2026-12-24 10:23 +06 — Version 1.1.0, first release through the Windows workflow
- **What:** Set the version to 1.1.0 and tagged it. The draft release has the Arch package and the AppImage, built and signed by hand, and the Windows installer, built and signed by the workflow, which ran its release job for the first time.
- **Files:** Cargo.toml, Cargo.lock, packaging/linux/PKGBUILD
- **Verified:** `cargo test`, clippy, and fmt pass on Linux; tests and clippy pass in the workflow on Windows Server 2025, which also installed, updated, and uninstalled the installer. All three files, downloaded again from the draft, match the public key in the app.
- **Limitations:** None of the 1.1.0 files was opened on a real desktop, and an update from 1.0.0 was not tried.

## 2026-12-24 23:30 +06 — Canvas size dialog
- **What:** Added "Canvas size" to the Edit menu, with the dialog from the design. The link button keeps the proportions while a side is typed, and is on each time the dialog opens. The layers are not scaled: they stay at the same place from the center, so the canvas is cut off or extended equally on opposite sides.
- **Files:** src/canvas_size.rs, src/app.rs, src/menubar.rs, src/editor/document.rs, assets/icons/, tests/screens.rs
- **Verified:** `cargo test` (also the ignored screen tests), clippy, and fmt pass on Linux. The menu and both states of the link button were compared with the design's values in rendered screens. Not tried on a desktop, and the Windows build was not checked.
- **Limitations:** The design doesn't say what happens to the layers, or where the canvas grows.

## 2026-12-24 23:40 +06 — Scroll to zoom
- **What:** The mouse wheel zooms the canvas in and out at the pointer, also with Ctrl or by pinching a touchpad. Dragging with the middle mouse button moves the zoomed view. All the way out shows the whole canvas, as before. Only the view changes, not the meme, the export, or the undo steps. Another canvas, or another canvas size, starts zoomed out.
- **Files:** src/editor/zoom.rs, src/editor/canvas.rs, src/editor/render.rs, src/editor/mod.rs, tests/screens.rs
- **Verified:** `cargo test` (also the ignored screen tests), clippy, and fmt pass on Linux. Zoomed screens were rendered and looked at. Not tried on a desktop or with a real wheel or touchpad, and the Windows build was not checked.
- **Limitations:** Letters are prepared at a few sizes, up to 512 pixels, and stretched between them to save memory, so very large ones look slightly soft while zoomed in. In the field for typing they can be smaller than the finished text.

## 2026-12-25 00:10 +06 — Text boxes that fit, stretch, and rotate
- **What:** Pulling a corner or side of a text box changes the box and no longer the font size. A box fits its text, up to 88% of the canvas width, until the user sets its width; a height set by the user is a minimum. Selected text boxes have a round handle above them for rotating, and the text toolbar has the rotation field that images had. A new text box says "Text" with all of it selected.
- **Files:** src/editor/canvas.rs, src/editor/document.rs, src/editor/render.rs, src/editor/toolbar.rs, tests/screens.rs
- **Verified:** `cargo test`, clippy, and fmt pass on Linux, as does the test that compares the preview with the exported image. Screens of fitted, pulled, and rotated boxes were checked by eye. Not tried with a real mouse; the Windows build is unchecked.
- **Limitations:** Text is typed in a level field, also in a rotated box. A box with a set width can only fit its text again through undo. `render_screens` was not run to the end, because the graphics card was out of memory.

## 2026-12-25 00:43 +06 — Version 1.2.0
- **What:** Set the version to 1.2.0 and tagged it. The draft release has the Arch package and the AppImage, built and signed by hand, and the Windows installer, built and signed by the workflow.
- **Files:** Cargo.toml, Cargo.lock, packaging/linux/PKGBUILD
- **Verified:** `cargo test`, clippy, and fmt pass on Linux; tests and clippy pass in the workflow on Windows Server 2025, which also installed, updated, and uninstalled the installer. This is the first time that the Windows build of the canvas size, zoom, and text box changes was compiled. All three files, downloaded again from the draft, match the public key in the app.
- **Limitations:** None of the 1.2.0 files was opened on a real desktop, and an update from 1.1.0 was not tried.

## 2026-12-26 10:12 +06 — Shape tool
- **What:** Added the shape tool (`S`) with circles, rectangles, triangles, and stars, and the toolbar from the design: shape, colors, outline width, and opacity. Dragging draws a shape, a click adds a small one, and Shift keeps the sides even. The tool stays active, as in the design: it moves and resizes the selected shape and draws everywhere else. The toolbar changes the selected shape, and the next one looks the same. Shapes are drawn as one mesh of rings, so that the outline doesn't show through see-through ones.
- **Files:** src/editor/shape.rs, src/editor/canvas.rs, src/editor/document.rs, src/editor/toolbar.rs, assets/icons/, tests/screens.rs, AGENTS.md
- **Verified:** `cargo test`, clippy, and fmt pass on Linux, as does the test that compares the preview with the exported image. The rendered shape tool was compared by eye with the values in the design's autosave, and with the saved file after the outline width and opacity were added there. Not tried with a real mouse; the Windows build is unchecked.
- **Limitations:** The design's toolbar for shapes has no rotation or alignment, so there are no controls for them.
