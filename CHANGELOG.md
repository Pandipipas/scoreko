# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

---

## [0.9.0] - 2026-12-30

### Added

- **Overlays:** Added the Scoreko scoreboard and commentary overlay skins, game-specific skin adaptation support, and a Tekken 8 adaptation for the Scoreko scoreboard skin.
- **Overlays:** Used the active pack's in-game image as the default overlay preview backdrop.
- **Dashboard:** Replaced the first-time setup checklist with interactive per-page onboarding tours.
- **Packs:** Added automatic GitHub mirror fallback when the primary packs repository is unavailable or fails during downloads.
- **Docs:** Added an overlay skins authoring guide, refreshed README screenshots, and added a pull request template.

### Changed

- **Dashboard:** Mirrored the right player panel on the scoreboard, equalized score button sizing, and changed the default score reset shortcut to `Alt+0`.
- **Tournament Hub:** Improved rendering and dropdown performance for 128+ player brackets and indexed player backup preview matching.
- **Core:** Added a default timeout on internal RPC calls (with opt-out for long-running operations) and honored `APP_USER_DATA_DIRECTORY` when resolving the local data directory.
- **CI:** Required signing keys on release builds, pinned GitHub Actions versions, enforced LF line endings via `.gitattributes`, and expanded automated test and ESLint coverage across WebSocket sync, reconnect handling, pack uninstalls, and updater markdown.

### Security

- **Dashboard:** Validated `http`/`https` schemes on external tournament links before opening them.
- **Updater:** Updated DOMPurify (both the app dependency and the static updater copy) to `3.5.2`.

### Fixed

- **Overlays:** Fixed commentary text shrinking to minimum size, hidden overlay text shrink, and redundant replicant churn.
- **Dashboard:** Hid the native search cancel icon on Linux, set empty clear values on clearable inputs, rejected multi-key global shortcut bindings, and fixed i18n fallbacks, dialog closing/timeouts, and shortcut sync.
- **Tournament Hub:** Fixed bracket tree connections and highlights using source matches, kept setup drafts local, and prevented overlapping bracket syncs.
- **Integrations:** Resolved start.gg entrant IDs per set, fixed history sync pagination caps, sorted recent Challonge tournaments by date with cached polling data, retained OAuth tokens when storage fails, and cleared the start.gg request cache on account switch.
- **Players:** Prevented CSV imports from overwriting existing players and stopped player history mixups across matching gamertags.
- **Backend:** Prevented player and history data wipes on startup or WebSocket errors.
- **Packs:** Aborted pack downloads cleanly on corrupted checksums and fixed a cancel-and-reinstall race condition.
- **Updater:** Fixed Hide and Later actions, flushed pending data before installing updates, and opened updater windows on demand.
- **Desktop:** Invoked the local Tauri CLI entrypoint directly without a shell wrapper during desktop builds.

---

## [0.8.0] - 2026-12-10

### Added

- **Core:** Replaced the NodeCG and Electron stack with a native Tauri v2 desktop app and an embedded Rust (Axum) HTTP/WebSocket server on `127.0.0.1:9090`.
- **Desktop:** Added Windows NSIS installers (`.exe` with EN/ES selector, license page, optional shortcuts/auto-start, and opt-in data removal on uninstall) and Linux packages (`.AppImage`, `.deb`, `.rpm`, desktop entry, and icons).
- **Updater:** Added signed in-app updates via `tauri-plugin-updater` and a post-update changelog window.
- **Desktop:** Added opt-in global keyboard shortcuts to control the scoreboard while Scoreko is not focused.
- **Dashboard:** Redesigned the scoreboard VS banner (with game pack colors and match pips), match console, player panels, commentary booth, sidebar, and main views.
- **Dashboard:** Added a searchable game selector with character counts, a Grand Finals Winners-side advantage toggle, per-booth commentator clear buttons, a first-time setup checklist, a command palette, and TO keyboard shortcuts.
- **Dashboard:** Added a match timer, stream queue alerts, match report history, station filtering, Bo3/Bo5 detection, FT5/FT7/FT10 formats, player availability indicators, profile sync, and quick tournament switching.
- **Dashboard:** Turned Settings and About into dialogs reachable from anywhere, added a global shortcuts tab, bilingual command palette search, and a live sync status indicator in the sidebar.
- **Tournament Hub:** Added a zoomable bracket tree view alongside the grid view (Winners, Losers, Grand Finals, and quick round shortcuts), live search, auto-sync with backoff on errors, and match status controls.
- **Players:** Added tournament history auto-sync and head-to-head rival stats for start.gg and Challonge.
- **Integrations:** Added station creation and assignment sync for start.gg and Challonge.
- **Backend:** Ported AES-256-GCM OAuth token encryption, SHA-256 pack verification, rate limiting, and JSON replicant storage to Rust.
- **Docs:** Added `SECURITY.md`, updated `README.md`, `CONTRIBUTING.md`, `.env.example`, and issue templates for Tauri v2 and Rust, and added `npm run app:build` and `npm run version:sync`.

### Changed

- **Core:** Moved local data (`replicants/`, `cfg/`, `player-history.json`, `packs/`, `logs/`, `encryption-key.txt`) to `~/.scoreko` (`%USERPROFILE%\.scoreko` on Windows) and set the `package.json` license field to `GPL-3.0-only`.
- **CI:** Updated GitHub Actions to run frontend format, lint, typecheck, tests, and Vite builds alongside `cargo fmt`, `cargo clippy`, `cargo test`, tag-vs-version checks, and Windows/Linux Tauri release builds.
- **Docs:** Kept project documentation in English and removed the separate Spanish README.
- **Backend:** Moved SHA-256 pack verification to a background task after startup, added 5 MB log rotation, outbound HTTP timeouts, response body limits, and a cap on parallel start.gg pagination requests.
- **Overlays:** Isolated sample previews with `?preview=sample` so previewing never touches live OBS state, added WebSocket ping/pong heartbeats, and added text auto-fit to the commentary overlay.
- **i18n:** Translated remaining English fallback messages across integrations, bracket actions, API errors, notifications, and player availability tooltips into Spanish.

### Security

- **Packs:** Restricted `character.slug` values from remote manifests to a strict allowlist to block path traversal, standardized `.webp` handling, and blocked private, CGNAT (`100.64.0.0/10`), and multicast IPs in pack repository URLs.
- **Updater:** Escaped HTML attributes in rendered release notes, restricted links to `http`/`https` opening in external windows, moved updater/changelog scripts to external files to enforce `script-src 'self'` CSP, and split Tauri capabilities per window.
- **Integrations:** Made OAuth callback `state` tokens single-use to block replay, and stripped URL query strings and fragments before logging HTTP errors so Challonge v1 API keys never land in `app.log`.
- **Desktop:** Blocked top-level `data:` WebView navigation and restricted external links to safe schemes.

### Fixed

- **Windows:** Reduced Windows Defender false positives by opening external URLs/paths with `ShellExecuteW`, embedding an application manifest, and tuning the release profile.
- **Desktop:** Delayed creating the main window until external link handlers are attached.
- **Integrations:** Always sent the JSON:API `Content-Type` header on Challonge v2.1 requests, restored Challonge OAuth login, fixed disconnecting providers, and stopped swallowing token storage errors.
- **Backend:** Serialized writes per replicant, switched Windows file writes to atomic `MoveFileExW` replacement, flushed pending writes on shutdown, batched start.gg entrant mappings, and fixed `RequestCache` concurrency and cancellation cleanup.
- **Updater:** Blocked concurrent update downloads, moved package installation off async worker threads, stopped auto-restarting when install fails, fixed overlapping progress polling timers, and clamped progress percentages and byte formatting.
- **Overlays:** Fixed scoreboard text auto-fit during CSS transitions and after fonts load, and prevented out-of-order flag image updates.
- **Dashboard:** Fixed direct `/#/settings` and `/#/about` routes not opening dialogs on load, country filter labels not updating when switching language, the ready-only match filter, bottom grid alignment, stale pack manifests after load errors, and command palette scrolling and focus.
- **CI:** Allowed unsigned Tauri release builds when no signing key is set.

---

## 0.7.1 - 2026-08-30 *(Legacy)*

### Fixed

- **Updater:** Kept a hidden main window open during background update downloads so the desktop app does not quit prematurely.
- **Updater:** Fixed static asset path resolution and state sync in the updater window, and set a dark native background (`#121212`) to prevent white flashes.
- **i18n:** Switched all desktop updater dialogs, alerts, and modal templates to English.

---

## 0.7.0 - 2026-08-25 *(Legacy)*

### Added

- **Tournament Hub:** Added a start.gg Stream Queue tab with Twitch and YouTube channel filtering, live queue status, and one-click push to the scoreboard.
- **Tournament Hub:** Added a start.gg Standings modal with a 1st/2nd/3rd podium (avatars and team tags) and a scrollable placements list.
- **Tournament Hub:** Added a Challonge tournament creation stepper supporting Single Elimination, Double Elimination, and Round Robin formats with slug validation and automatic bracket attachment.
- **Tournament Hub:** Added a Challonge management dialog with lifecycle controls (Start, Finalize, Reset), single and bulk participant import, seed shuffling, and tournament detachment.
- **Tournament Hub:** Added a match card context menu to mark sets underway or reset completed matches with confirmation.
- **Dashboard:** Replaced the Settings integrations list with a side-by-side comparison table of start.gg and Challonge features.
- **Integrations:** Added start.gg GraphQL queries and mutations for stream queues, stations, standings, marking sets in progress, and resetting sets.
- **Integrations:** Added Challonge REST endpoints for tournament creation, lifecycle transitions, match state controls, and batch participant operations.
- **i18n:** Added English and Spanish translations for the new tournament management dialogs, stream queue, standings, match controls, and integrations table.

### Changed

- **Tournament Hub:** Updated the setup header to display the active tournament name, provider badges, and quick actions for stream queue, standings, and management.
- **Dashboard:** Expanded the bracket store to handle stream queues, standings, match state mutations, and Challonge lifecycle actions.

---

## 0.6.0 - 2026-08-19 *(Legacy)*

### Added

- **Tournament Hub:** Added a manual refresh button with a loading indicator to the header when updating bracket matches.
- **Tournament Hub:** Highlighted the active stream match on bracket match cards.

### Changed

- **Players:** Simplified country selection across player and settings panels and switched flag lookups to `country-list` for a smaller bundle.
- **Dashboard:** Consolidated shared design tokens, spacing, and CSS utilities across views.
- **Backend:** Migrated the NodeCG extension codebase to native Node.js ES Modules (`NodeNext`).
- **Backend:** Wrapped RPC message handlers in consistent error handling with standardized error acknowledgments.

### Fixed

- **Packs:** Added case-insensitive prefix search in pack character selectors.
- **Tournament Hub:** Preserved player country flags when pushing bracket matches to the scoreboard.
- **Tournament Hub:** Fixed lost reactivity on quick matches and match cards when updating replicants.
- **Dashboard:** Fixed automatic population of the manual game name field in Settings.
- **Overlays:** Fixed `font-family` CSS variable inheritance in OBS browser source overlays.

---

## 0.5.0 - 2026-08-08 *(Legacy)*

### Added

- **Overlays:** Added a toggleable live overlay preview to the Graphics view.
- **Players:** Reworked player database management and import, and added a configurable default country setting.
- **Integrations:** Added persistent connections, retry backoff, and fallback asset packs for start.gg and Challonge.
- **Dashboard:** Grouped notification presets, removed duplicates, added micro-interactions and panel transitions, and completed missing English and Spanish translations.
- **Overlays:** Improved font rendering, FitText scaling, and dynamic caster layout support.
- **Docs:** Added UI screenshots to `README.md` and intellectual property notices and trademark disclaimers to `LICENSE`.

### Changed

- **Dashboard:** Aligned max-width and top padding across views, added dashboard and sidebar animations, and restored glass panel styling in Tournament Hub.

### Fixed

- **Dashboard:** Fixed vertical stretching and spacing inconsistencies across panels and closed the preview iframe tag in the Graphics view.
- **Packs:** Caught async errors in pack download and update handlers.
- **Core:** Excluded test files from the extension bundle build.
- **Desktop:** Removed the auto-zoom listener, enforced a 1600x900 minimum window size, added sibling-repo bundle path resolution, and allowlisted auto-updater modules in the security surface check.

---

## 0.4.0 - 2026-08-01 *(Legacy)*

### Added

- **Dashboard:** Added a centralized toast notification system, a live overlay preview iframe in Graphics, and API authentication status badges in the sidebar.
- **CI:** Added a GitHub Actions workflow running lint, typecheck, and build checks.
- **Docs:** Expanded `CONTRIBUTING.md` with setup instructions and linked it from `README.md`.

### Changed

- **Backend:** Added validation and error-handling middleware for messages, replaced the FIFO participant cache with an LRU cache, split `startgg`, `challonge`, and `packs` into separate modules, and improved TypeScript type separation.
- **Dashboard:** Switched confirmation prompts to native Quasar dialogs and updated English and Spanish translations.
- **Desktop:** Translated static loading and error pages to English and matched them to the Scoreko glass panel theme.

### Fixed

- **Security:** Hardened pack ID validation against path traversal, moved the encryption key outside the NodeCG bundle directory, and indexed OAuth sessions by state for `O(1)` lookup.
- **Desktop:** Prevented the startup loading progress bar from jumping backwards.

---

## 0.3.0 - 2026-07-23 *(Legacy)*

### Added

- **Tournament Hub:** Added live bracket search, attachment, and management for start.gg and Challonge, including an Active Match Banner, match cards with seeds and avatars, a Quick Matches sidebar panel, and shared bracket state for overlays.
- **i18n:** Added Spanish alongside English with runtime language switching.
- **Packs:** Added game version and pack version badges to pack cards.
- **Backend:** Added token-bucket rate limiting and response caching for start.gg GraphQL requests, SSRF URL validation for remote pack sources, and a backend test suite.
- **Overlays:** Bundled `Bebas Neue`, `Gilroy ExtraBold`, and `M PLUS Rounded 1c` fonts in the `opeik/runback` and `opeik/commentary` overlays.
- **Packs:** Added and updated game asset packs (headers, hero images, logos, and rosters) for *2XKO*, *Vampire Savior*, *Virtua Fighter 5 R.E.V.O. World Stage*, *BlazBlue Central Fiction*, *Dragon Ball FighterZ*, *Fatal Fury: City of the Wolves* (added Kenshiro & Mr. Karate III), *Granblue Fantasy Versus: Rising*, *Invincible VS* (added Immortal & Universa), *Rivals of Aether II*, *Street Fighter 6* (added Yasmine), and *Tekken 8*.

### Changed

- **Dashboard:** Redesigned the control panel with glassmorphism panels, tabbed navigation, reworked player/score controls (profile search, country pickers, character selectors), and updated commentary controls (avatar previews, quick clear, side swap).
- **Overlays:** Added `locale` (`en` | `es`) to graphics settings for overlay language sync.
- **Integrations:** Refactored set reporting, token management, state validation, and error handling for start.gg and Challonge.
- **Packs:** Replaced `packVersion` with `gameVersion` across pack registries and manifests, and improved SHA-256 verification, local serving, and download queues.

### Fixed

- **Packs:** Fixed newly added character detection during pack updates to prevent false positives when diffing local and remote rosters.

---

## 0.2.2 - 2026-07-16 *(Legacy)*

### Changed

- **Core:** Updated remaining MIT license references to `GPL-3.0`.

### Fixed

- **Packs:** Fixed image URL resolution for newly added characters when updating asset packs.

---

## 0.2.1 - 2026-07-14 *(Legacy)*

### Changed

- **Core:** Changed the project license from MIT to `GPL-3.0`.
- **Desktop:** Parallelized Electron wrapper and NodeCG extension startup, deferred heavy imports, and moved file I/O to async operations to cut cold-boot latency.
- **Desktop:** Dropped dev dependencies and unused Chromium locales from release builds to reduce Windows installer size.
- **Dashboard:** Enabled route-level code splitting and converted large PNG assets to WebP to reduce initial load size.
- **Packs:** Moved pack downloads, SHA-256 verification, and local registry reads to non-blocking async I/O.
- **Docs:** Added troubleshooting notes for slow first launches caused by antivirus scans.

### Fixed

- **Dashboard:** Added network timeouts and response checks when fetching GitHub releases so the dashboard cannot hang.
- **Packs:** Fixed absolute path resolution when serving local pack assets.
- **Desktop:** Fixed closing the app during first-boot setup skipping the setup screen on the next launch.
- **Core:** Cleared temporary player cleanup intervals and dangling shutdown fallback timers.
- **Updater:** Prevented duplicate UI event listeners from registering for the same update check.

### Security

- **Backend:** Bound the internal server strictly to `localhost`, moved OAuth tokens to encrypted server-side storage, and hardcoded the official OAuth proxy URL to prevent redirect abuse.
- **Packs:** Added SHA-256 integrity verification, MIME type allowlisting for served files, and pack ID sanitization.
- **Desktop:** Escaped HTML in OAuth error callbacks and the changelog window to prevent XSS.

---

## 0.2.0 - 2026-07-11 *(Legacy)*

### Added

- **Dashboard:** Added a configurable Swap Sides shortcut (`S` by default) to swap players and scores on the scoreboard.
- **Packs:** Displayed game version alongside pack version and flagged newly added characters by comparing against remote manifests.

### Changed

- **Updater:** Rebuilt updates on `electron-updater` with a post-update changelog window.
- **Dashboard:** Reworked Settings with URL-synced tabs, linked Players directly to the integrations tab, redesigned the About page with initial i18n support, and rewrote Challonge manual setup instructions.
- **Packs:** Updated the default asset packs repository URL.

---

## 0.1.0 - 2026-07-06 *(Legacy)*

### Added

- **Overlays:** Added OBS scoreboard and commentator overlays.
- **Integrations:** Added player lookup for start.gg and Challonge.
- **Packs:** Added downloadable game asset packs from remote repositories.
- **Desktop:** Added a standalone desktop executable build.
- **Dashboard:** Added an interactive control panel to manage overlays and live broadcast state.

---

> **Note:** Versions prior to `0.8.0` (`0.1.0` - `0.7.1`) belong to the archived NodeCG/Electron generation in [Pandipipas/scoreko-legacy](https://github.com/Pandipipas/scoreko-legacy).

[Unreleased]: https://github.com/Pandipipas/scoreko/compare/v0.9.0...main
[0.9.0]: https://github.com/Pandipipas/scoreko/releases/tag/v0.9.0
[0.8.0]: https://github.com/Pandipipas/scoreko/releases/tag/v0.8.0
