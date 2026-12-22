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
