# personafix

<!-- First release: remove from here -->

> [!WARNING]
> **This is the first release (0.150.2). Before you try it:**
>
> - **Not tried by hand on a Mac.** The installers for Windows and Linux have been tried and work. On macOS only the automatic tests have run.
>   The viewer for your own book PDFs has only been used on Linux.
> - **On Linux you need a system from 2022 or later,** such as Ubuntu 22.04 or Debian 12.
> - **On a Mac you need an Apple chip** (M1 or later). There is no installer for Intel Macs.
> - **Windows will probably warn you,** because the installers aren't signed. Only open ones from the
>   [releases page](https://github.com/dmcbane/personafix/releases) of this project.
> - **macOS may refuse to open the app** and say that it "is damaged". That's because it isn't signed either.
>   [What to do then](docs/setup.md#opening-the-installers).
> - **The rules data of the books isn't included.** You [make it yourself](docs/setup.md#2-game-data) from the source, or open the player package that your game
>   master sends you, if it has the data in it.
>
> Something doesn't work? [Tell us](https://github.com/dmcbane/personafix/issues), with your system and what you did.

<!-- to here -->

[![CI](https://github.com/dmcbane/personafix/actions/workflows/ci.yml/badge.svg)](https://github.com/dmcbane/personafix/actions/workflows/ci.yml)

<p align="center">
  <img src="docs/logo.png" alt="personafix — Shadowrun Character Management" width="600">
</p>

*Because every street sam needs a clean override.* Create and manage Shadowrun characters with a suite of tools that make "becoming someone else" easy.

**[Project Homepage](https://dmcbane.github.io/personafix/)** | **[Set it up](docs/setup.md)** | **[Changelog](CHANGELOG.md)**

## Features

- **Three editions** — SR4, SR5 and SR6 in the same app, with their usual ways to make a character: Build Points, karma, priorities, Sum to Ten, point buy and life modules
- **Character builder** — attributes, skills, qualities, magic, gear, augmentations, vehicles and contacts, with real-time validation and point tracking
- **At the table** — a play view with damage, Edge, ammunition, dice, magic, the Matrix and vehicles
- **For the game master** — the group side by side, Initiative order, opponents, light and noise, hosts with IC, team maneuvers and chases
- **Virtual tabletops** — writes characters of all three editions for FoundryVTT, and SR5 and SR6 ones for two of Roll20's sheets each
- **Chummer files** — reads characters from Chummer for SR4 and SR5, and writes them
- **Your table's rules** — house rules, books to choose from, custom data and an editor for entries of your own
- **Sheets** — PDF, HTML and text, also from templates of your own
- **[Your own books](docs/book-texts.md)** — opens your PDFs inside the app at the page of a quality, weapon or spell, with search
- **[Plugins](docs/plugins.md)** and an optional **[hub](docs/hub.md)** that a group runs itself
- **Suits your eyes** — dark, light and high contrast, themes for color blindness, a theme editor, a font for people with dyslexia, and four sizes of text
- **Seven languages** — English, German, French, Spanish, Japanese, Brazilian Portuguese and Chinese
- **Append-only career ledger** — every change is an event; the current character sheet is always a projection of creation base + career history
- **Portable character files** — each campaign is a `.srx` SQLite file you can copy, email, or back up
- **Rules engine in pure Rust** — compiles to native code and WASM, with no input or output of its own
- **Game data migration** — SR4 and SR5 data come from the XML files of ChummerGenSR4 and Chummer5a, SR6 data from your own PDFs of the books

## Guides

| Guide | For |
|---|---|
| [Setting up a new machine](docs/setup.md) | Everybody: tools, game data, starting and updating the app |
| [Running a campaign](docs/campaign-guide.md) | Game masters: campaign, house rules, inviting players, a session from start to end |
| [Playing with personafix](docs/player-guide.md) | Players: joining, making a character, playing and advancing it |
| [Where characters live](docs/characters-and-files.md) | Which copy counts, backups, moving characters and computers |
| [The online hub](docs/hub.md) | Whoever runs the group's server |

Also: [the game master's screen in detail](docs/game-master.md), [your own books in the app](docs/book-texts.md), [files for Chummer](docs/chummer-files.md),
[your own sheets](docs/own-sheets.md), [plugins](docs/plugins.md) and [translations](docs/translations.md).

**In one sentence:** each character lives in one campaign file (`.srx`) on one computer, and what a group shares over a hub are copies to read.

## Quick Start

Installers for Linux, macOS and Windows are on the [releases page](https://github.com/dmcbane/personafix/releases). To make the game data, or to
work on the app, you need its source:

### Prerequisites

- [Rust](https://rustup.rs/) (stable)
- [Node.js](https://nodejs.org/) (LTS)
- System libraries for Tauri ([see Tauri prerequisites](https://v2.tauri.app/start/prerequisites/))

### Development

```sh
git clone https://github.com/dmcbane/personafix.git
cd personafix
make install    # Install Node dependencies
make game-data  # Make the game data, see below
make dev        # Launch the desktop app with hot reload
```

### Game Data

Rules text and tables of the books aren't in this repository. The app works on a `game_data.db` that you
make yourself:

```sh
make game-data           # fetches the Chummer data, reads your SR6 PDFs in vendor/6e-books/, writes game_data.db
make rebuild-game-data   # makes it anew after a change in vendor/ or an update of personafix
make extract-texts       # optional: texts to read in the app, from your own PDFs, see docs/book-texts.md
```

See [Setting up a new machine](docs/setup.md) for what each step needs and for private corrections.

### Build Production Installers

```sh
make build
```

Produces native installers in `target/release/bundle/`:
- **Linux**: `.AppImage` + `.deb`
- **macOS**: `.dmg`
- **Windows**: `.msi` + `.exe`

### Run Tests

```sh
make test       # Rust tests that need no game data
make test-all   # All Rust tests (needs vendor/ and game_data.db)
make lint       # Clippy + TypeScript type check
make help       # Show all available commands
```

## Architecture

```
personafix/
  crates/core/          Pure Rust rules engine for all editions
  crates/data/          SQLite data repository + schema migrations
  crates/import-export/ Chummer character files, reading and writing
  crates/hub/           Server where a group shares characters
  crates/migrate/       XML -> SQLite game data migration tool
  apps/desktop/         Tauri 2.x desktop app
    src-tauri/            Rust backend (IPC commands)
    src/                  React + TypeScript + Tailwind frontend
    e2e/                  Browser scenarios that drive the real app
  plugins/              Sample plugins
  tools/                SR6 book extractor, check of translations
```

The **rules engine** (`crates/core`) is the heart of the project. It has no I/O, no database, no UI dependencies — just pure game math behind a `CharacterRules` trait that each edition implements. This makes it testable and portable; CI builds it for WASM too.

The **desktop app** uses [Tauri](https://tauri.app/) to wrap the rules engine with a React frontend. All changes of a character in play are events that are appended to its ledger, and the character is worked out from them anew.

For more details, see [CLAUDE.md](CLAUDE.md) (development guide) or the [design document](docs/shadowrun-manager-implementation-plan.docx).

## Roadmap

| Phase | Target | Status |
|-------|--------|--------|
| Phase 1 | Desktop app (Tauri + React) | In progress |
| Phase 2 | Web app | Dropped in favour of the companion |
| Phase 3 | Mobile companion for play, on Android first (Tauri Mobile) | [Planned](docs/mobile-plan.md) |

See the [CHANGELOG](CHANGELOG.md) for version history.

## License

Dual-licensed under [MIT](LICENSE-MIT) and [Apache 2.0](LICENSE-APACHE).
