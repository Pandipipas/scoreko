<div align="center">
  <a href="https://github.com/Pandipipas/scoreko">
    <img src="docs/assets/logo.png" alt="Scoreko Logo" width="96" height="96">
  </a>

  <h1>Scoreko</h1>

  <p>
    <strong>By TOs, for TOs.</strong><br />
    A lightweight desktop control panel and OBS overlay manager for fighting game broadcasts.
  </p>

  <p>
    <a href="https://github.com/Pandipipas/scoreko/releases/latest"><strong>Download Latest Release</strong></a>
    &middot;
    <a href="CHANGELOG.md">Changelog</a>
    &middot;
    <a href="https://github.com/Pandipipas/scoreko/issues/new?template=bug_report.yml">Report a Bug</a>
    &middot;
    <a href="https://github.com/Pandipipas/scoreko/issues/new?template=feature_request.yml">Request a Feature</a>
  </p>

  <p>
    <a href="https://github.com/Pandipipas/scoreko/actions/workflows/ci.yml?query=branch%3Adev"><img src="https://img.shields.io/github/actions/workflow/status/Pandipipas/scoreko/ci.yml?branch=dev&style=for-the-badge&label=CI" alt="CI Status"></a>
    <a href="https://github.com/Pandipipas/scoreko/releases/latest"><img src="https://img.shields.io/github/v/release/Pandipipas/scoreko?style=for-the-badge" alt="Latest Release"></a>
    <a href="https://github.com/Pandipipas/scoreko/issues"><img src="https://img.shields.io/github/issues/Pandipipas/scoreko.svg?style=for-the-badge" alt="Issues"></a>
    <a href="https://github.com/Pandipipas/scoreko/blob/main/LICENSE"><img src="https://img.shields.io/github/license/Pandipipas/scoreko.svg?style=for-the-badge" alt="GPL-3.0 License"></a>
  </p>
</div>

---

## Why Scoreko?

Running a local or online bracket is already chaotic enough without fighting your overlay tool between sets. I built Scoreko so you can update scores, swap sides, pull matches from your bracket, and keep OBS happy without hogging half your RAM while streaming.

It ships as a standalone desktop app for **Windows** and **Linux**, runs its own local overlay server automatically on `localhost:9090`, and stays out of your way during Top 8.

---

## What It Does

- **Live Scoreboard & Commentary Overlays:** Drop two Browser Sources into OBS and update everything in real time — no manual refreshes, no extra runtime to install. Switch skins from the Graphics tab, and test changes safely in the preview window without ever touching your live stream.
- **Built for Fast Set Turnarounds:** Opt-in global shortcuts let you bump scores or swap sides while you are focused on OBS, chat, or your bracket tab. There is also a command palette, keyboard hints, a match timer, automatic Bo3/Bo5 detection, and FT5/FT7/FT10 formats.
- **start.gg & Challonge Integration:** Sign in to browse brackets, watch the start.gg Stream Queue with live alerts, filter or assign stations, push the next match straight to the scoreboard, and report results without alt-tabbing back and forth. Your credentials are stored encrypted on your machine.
- **Player Database & Match History:** Keep player tags, teams, country flags, and per-game character picks in one place, complete with availability indicators, tournament history, and head-to-head rival stats.
- **Downloadable Game Packs:** Grab character portraits, logos, and game palettes straight from remote packs inside the app instead of hunting down transparent PNGs ten minutes before pools start.
- **English & Spanish UI:** Switch the dashboard language anytime from Settings.
- **Built-In Updates:** Scoreko checks for signed updates and installs them from inside the app, then shows you what changed after restarting.

---

## Screenshots

<details open>
  <summary><b>Dashboard</b></summary>
  <br />
  <img src="docs/assets/screenshots/dashboard.png" alt="Dashboard" width="100%">
</details>

<details>
  <summary><b>Tournament Hub</b></summary>
  <br />
  <img src="docs/assets/screenshots/tournament.png" alt="Tournament Hub" width="100%">
</details>

<details>
  <summary><b>Bracket Tree</b></summary>
  <br />
  <img src="docs/assets/screenshots/bracket-tree.png" alt="Bracket Tree" width="100%">
</details>

<details>
  <summary><b>Graphics & Safe Preview</b></summary>
  <br />
  <img src="docs/assets/screenshots/graphics.png" alt="Graphics" width="100%">
</details>

<details>
  <summary><b>Game Packs</b></summary>
  <br />
  <img src="docs/assets/screenshots/game-packs.png" alt="Game Packs" width="100%">
</details>

<details>
  <summary><b>Players</b></summary>
  <br />
  <img src="docs/assets/screenshots/players.png" alt="Players" width="100%">
</details>

<details>
  <summary><b>Player Profile & Match History</b></summary>
  <br />
  <img src="docs/assets/screenshots/player-profile.png" alt="Player Profile & Match History" width="100%">
</details>

<details open>
  <summary><b>Scoreboard Overlay</b></summary>
  <br />
  <img src="docs/assets/screenshots/scoreboard-overlay.png" alt="Scoreboard Overlay" width="100%">
</details>

---

## Quick Start

### 1. Download and Install

Grab the latest build for your system from the [Releases page](https://github.com/Pandipipas/scoreko/releases/latest):

- **Windows:** Installer (`.exe`)
- **Linux:** `.AppImage`, `.deb`, or `.rpm`

Launch **Scoreko** and follow the first-time setup checklist. It automatically starts the local overlay server on `localhost:9090` and opens the control panel. If you ever want to control Scoreko from a second monitor or browser tab, you can also open `http://localhost:9090/dashboard`.

### 2. Add the Overlays to OBS

Open the **Graphics** tab in Scoreko. You have two options:

- **Drag and drop:** Drag the overlay button straight from Scoreko into your OBS scene to create the Browser Source automatically.
- **Manual URL:** Add a new Browser Source in OBS and paste one of these URLs:

| Overlay    | URL                                         |
| :--------- | :------------------------------------------ |
| Scoreboard | `http://localhost:9090/graphics/scoreboard` |
| Commentary | `http://localhost:9090/graphics/commentary` |

Recommended OBS Browser Source settings:

- **Width:** `1920` / **Height:** `1080`
- **FPS:** `60`
- Check **Shutdown source when not visible**
- Check **Refresh browser when scene becomes active**

---

## Where Your Data Lives

Scoreko keeps all your local data in `~/.scoreko` on Linux or `%USERPROFILE%\.scoreko` on Windows, so updating the app will not wipe your setup:

| Path                  | What Is Inside                                                  |
| :-------------------- | :-------------------------------------------------------------- |
| `replicants/`         | Saved scores, players, commentary, and overlay settings (JSON)  |
| `cfg/`                | App preferences and global shortcut bindings                    |
| `player-history.json` | Synced tournament results and head-to-head player stats         |
| `packs/`              | Installed game packs (portraits, logos, icons)                  |
| `logs/`               | App logs (handy if you ever need to attach one to a bug report) |
| `encryption-key.txt`  | Local key used to encrypt your start.gg and Challonge tokens    |
| `.env`                | Optional overrides (see [`.env.example`](.env.example))         |

---

## Troubleshooting

### Port `9090` is already in use

If another app is already using port `9090`, create or edit `.env` inside your `.scoreko` folder, set `APP_PORT` to a free port (see [`.env.example`](.env.example)), restart Scoreko, and update your OBS Browser Source URLs to match.

### Windows Defender pops up on first install

Because Scoreko is an indie open-source app without an expensive EV code-signing certificate, Windows SmartScreen or Defender can occasionally flag a fresh release. Releases are built directly from this repository via GitHub Actions — if you prefer, you can also build it yourself from source below.

---

## Building from Source (For Developers)

If you want to hack on Scoreko, add a new overlay skin, or build it yourself, here is what powers it under the hood:

[![Rust](https://img.shields.io/badge/rust-%23000000.svg?style=for-the-badge&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Tauri](https://img.shields.io/badge/tauri-%2324C8DB.svg?style=for-the-badge&logo=tauri&logoColor=%23FFFFFF)](https://v2.tauri.app/)
[![Axum](https://img.shields.io/badge/Axum-000000?style=for-the-badge&logo=rust&logoColor=white)](https://github.com/tokio-rs/axum)
[![Vue](https://img.shields.io/badge/Vue.js-35495E?style=for-the-badge&logo=vuedotjs&logoColor=4FC08D)](https://vuejs.org/)
[![Vite](https://img.shields.io/badge/vite-%23646CFF.svg?style=for-the-badge&logo=vite&logoColor=white)](https://vitejs.dev/)
[![TypeScript](https://img.shields.io/badge/typescript-%23007ACC.svg?style=for-the-badge&logo=typescript&logoColor=white)](https://www.typescriptlang.org/)
[![Quasar](https://img.shields.io/badge/Quasar-%231976D2.svg?style=for-the-badge&logo=quasar&logoColor=white)](https://quasar.dev/)

### Prerequisites

- Node.js `24+` and npm
- Rust (stable toolchain and `cargo`)
- Git
- [Tauri v2 system prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS

### Setup

```sh
git clone https://github.com/Pandipipas/scoreko.git
cd scoreko
npm ci
cp .env.example .env
```

Optional sanity check for your Node.js, Rust, and Tauri setup:

```sh
npm run tauri info
```

Run in development mode (note: the very first Rust build takes a couple of minutes):

```sh
npm run app:dev
```

Build a production desktop package for your current OS:

```sh
npm run app:build
```

<details>
  <summary><b>Useful development scripts</b></summary>
  <br />

| Command                                           | What it does                                                               |
| :------------------------------------------------ | :------------------------------------------------------------------------- |
| `npm run dev`                                     | Start the Vite dev server for the frontend                                 |
| `npm run build`                                   | Build the frontend into `dist/`                                            |
| `npm run app:dev`                                 | Run the Tauri desktop app in development mode                              |
| `npm run app:build`                               | Build the app and OS installers                                            |
| `npm run check`                                   | Run Prettier, ESLint, TypeScript checks, and frontend unit tests           |
| `cargo test --manifest-path src-tauri/Cargo.toml` | Run Rust backend tests                                                     |
| `npm run version:sync`                            | Sync the version from `package.json` to `Cargo.toml` and `tauri.conf.json` |

</details>

---

## Contributing & Feedback

If something breaks mid-set or you have an idea that would save you clicks on tournament night, open an issue on [GitHub Issues](https://github.com/Pandipipas/scoreko/issues).

Pull requests are always welcome too — check [CONTRIBUTING.md](CONTRIBUTING.md) for branch flow, checks, and code style, [docs/OVERLAY_SKINS_GUIDE.md](docs/OVERLAY_SKINS_GUIDE.md) if you want to create an OBS overlay skin, or [SECURITY.md](SECURITY.md) if you need to report a security issue privately.

---

## License & Disclaimer

Scoreko is open-source software licensed under the **GNU General Public License v3.0 (GPL-3.0)**. See [LICENSE](LICENSE) for the full text.

All game titles, logos, character names, and character artwork shown in screenshots or game packs belong to their respective copyright and trademark owners (including Bandai Namco Entertainment, Riot Games, Capcom, Arc System Works, Aether Studios, SNK, and Nintendo). Scoreko is an independent open-source broadcast tool and is not affiliated with, endorsed by, or sponsored by any game publisher, developer, or tournament organizer.

---

## Contact

[X (Twitter)](https://x.com/Pandipipas) &middot; [GitHub](https://github.com/Pandipipas)
