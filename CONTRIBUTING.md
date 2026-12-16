# Contributing

Thanks for taking an interest in Scoreko. Bug reports, fixes and small features are all welcome.

## Before you start

- For anything bigger than a bug fix, open an issue first so we can agree on the approach.
- Check the existing issues to avoid duplicates.

## Setup

Follow [Building from source](README.md#building-from-source). You need Node.js 24+ and a stable Rust toolchain (`npm run tauri info` prints environment diagnostics).

## Checks

Run these before opening a pull request. CI runs the same ones.

```bash
npm run version:check
npm run check
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

## Project layout

| Path                         | What is there                                                                             |
| :--------------------------- | :---------------------------------------------------------------------------------------- |
| `src-tauri/`                 | Rust backend: Axum server, replicant store, start.gg / Challonge clients, packs, updater  |
| `src/dashboard/`             | Control panel (Vue 3, Quasar, Pinia)                                                      |
| `src/graphics/`              | OBS overlays and their skins                                                              |
| `src/shared/`, `src/bridge/` | Code shared between panel and overlays, including the WebSocket/RPC bridge                |
| `schemas/`                   | JSON schemas for the persisted replicants (TypeScript types live in `src/types/schemas/`) |
| `static/`                    | Assets bundled with the desktop app (icons, update and changelog windows)                 |

## Creating overlay skins

Want to contribute a new OBS Scoreboard or Commentary skin? Read the [Overlay Skins Guide](docs/OVERLAY_SKINS_GUIDE.md) for the folder structure, shared composables, preview workflow, and broadcast-safe checklist.

## Commits and pull requests

Commit messages follow Conventional Commits (`<type>(<scope>): <short imperative description>`, max 72 chars, no trailing period): `feat`, `fix`, `ui`, `refactor`, `perf`, `style`, `docs`, `test`, `build`, `ci`, `chore`. You can enable the commit template with `git config commit.template .gitmessage`.

Branch from `dev` (`feat/...`, `fix/...`, `docs/...`) and open pull requests targeting `dev` (merged via squash merge). `main` is reserved for releases and hotfixes. Keep pull requests focused: one logical change, with tests when touching backend logic. UI changes are easier to review with a screenshot.

## License

By contributing you agree that your work is released under the [GPL-3.0](LICENSE).
