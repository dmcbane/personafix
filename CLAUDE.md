# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

**personafix** is a ShadowRun character creation and management tool supporting the SR4, SR5 and SR6 editions. Named after the in-game "personafix" chip. Roadmap: Desktop (Tauri + React) -> Mobile companion for play (Tauri Mobile, Android first; `docs/mobile-plan.md`). There will be no web version. The plan of open work is `docs/harness/backlog.md`.

## Quick Start

```sh
make install    # Install Node dependencies (first time)
make game-data  # Make game_data.db from scratch (rebuild-game-data: anew from vendor/; docs/setup.md)
make dev        # Launch the desktop app in dev mode
make test       # Run the Rust tests that need no game data
make test-all   # Run all Rust tests (needs vendor/ and game_data.db)
make check-wasm # Build crates/core for WASM
make lint       # Clippy + TypeScript type check
make build      # Build production installers
make help       # Show all available commands
```

## Build & Test Commands

```sh
cargo build                          # Build all crates
cargo test                           # Run the tests that need no game data
cargo test -- --include-ignored      # Run all tests (needs vendor/ and game_data.db)
cargo test -p personafix-core        # Test only the core crate
cargo test -p personafix-desktop     # Test desktop IPC commands
cargo test <test_name>               # Run a single test by name
cargo clippy -- -D warnings          # Lint (treat warnings as errors)
cargo fmt --all --check              # Check formatting
cargo fmt --all                      # Auto-format
```

Desktop app (Tauri):
```sh
cd apps/desktop && npm run tauri dev     # Dev mode with hot reload
cd apps/desktop && npm run tauri build   # Production installers
```

## Architecture

Cargo workspace:

- **`crates/core`** — Pure rules engine. No I/O, no DB, no UI. Must compile to both native and WASM. Contains:
  - `model/` — Pure data types (Character, Attributes, Skills, Qualities, Gear, Magic, Ledger events, etc.)
  - `rules/` — `CharacterRules` trait with `SR4Rules`, `SR5Rules` and `SR6Rules` implementations. All game math lives here.
  - `engine/` — Improvement resolver, modifier stacker
  - `ledger/` — Append-only event types and projection logic (replays events to compute current state)

- **`crates/data`** — `GameDataRepository` trait + SQLite implementation. SQLite migrations in `crates/data/migrations/`.

- **`crates/migrate`** — Makes `game_data.db` from the data files of ChummerGenSR4/Chummer5a, private corrections and the SR6 books (`make migrate`).

- **`crates/import-export`** — Chummer character files (`.chum`, `.chum5`), reading and writing.

- **`crates/hub`** — Server where a group shares characters (`docs/hub.md`).

- **`apps/desktop/src-tauri`** — Tauri 2.x desktop app. IPC commands in `commands/` (testable `*_db` functions + thin Tauri wrappers). State management in `state.rs`. React frontend in `apps/desktop/src/`.

Frontend: React 19 + TypeScript + Vite + Tailwind CSS + Zustand. Character store in `src/store/characterStore.ts`.

## Key Design Constraints

- **Append-only ledger**: Character state is never mutated in place. All changes are events. Current sheet is a projection. The `ledger` table has triggers preventing UPDATE/DELETE.
- **Edition as a discriminant**: the editions coexist via trait dispatch (`CharacterRules`), not boolean flags.
- **Essence as centessence**: Stored as integer hundredths (600 = 6.00) to avoid floating point.
- **Game-data catalogue**: `catalog` table holds every Chummer item as JSON, keyed by edition + kind (`"<file>/<container>"`, e.g. `armor/mods`). Prefer it over the older typed tables for new work.
- **Migrations are embedded** (`personafix_data::MIGRATOR`) and shared by `game_data.db` and `.srx` files. Never edit a released migration.
- **Chummer is GPL-3**: learn behaviour from `vendor/`, write original code, never translate it. See the parity section of `docs/harness/backlog.md`.
- **Portable character files**: Each campaign is a `.srx` SQLite file.
- **IPC commands are testable**: Core logic extracted into `*_db` functions taking `&SqlitePool`, tested against in-memory SQLite. Tauri `#[command]` functions are thin wrappers.

## CI/CD

- **CI** (`.github/workflows/ci.yml`): Runs on push to main and PRs. Tests, clippy, fmt check, TypeScript type check, translations, `crates/core` for WASM, the sample plugins and the SR6 extractor.
- **Release** (`.github/workflows/release.yml`): Triggered by `v*.*.*` tags. Builds Tauri installers for Linux, macOS, Windows via `tauri-apps/tauri-action`. Creates draft GitHub Release with artifacts.

To release: first a trial on all three systems, `gh workflow run release.yml` (makes no release), then tag the version of `Cargo.toml`, `git tag vX.Y.Z && git push --tags`

## Licensing

Dual-licensed under MIT and Apache 2.0.

## Design Reference

`docs/shadowrun-manager-implementation-plan.docx` contains the full implementation plan (3-phase roadmap, schema, IPC surface, deployment). Binary .docx — open externally to review.
