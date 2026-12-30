# Setting up a new machine

From nothing to a running app with its game data. It takes a few commands and, the first time, a while to compile.

There are also finished installers on the [releases page](https://github.com/dmcbane/personafix/releases). They come without the game
data. If your game master sends you a [player package](player-guide.md) with the data in it, an installer is all you need. Otherwise make
the data as described here, and [show the file to the app](#3-start-the-app).

Afterwards, go on with [Running a campaign](campaign-guide.md) or [Playing with personafix](player-guide.md).
Coming from another computer? [Moving to a new computer](characters-and-files.md#moving-to-a-new-computer) says what else to bring along.

## Opening the installers

The installers aren't signed, so your system can't tell who made them. Only open ones from the
[releases page](https://github.com/dmcbane/personafix/releases) of this project.

**Windows** may show "Windows protected your PC". Choose **More info**, then **Run anyway**.

**macOS** may say that the app "is damaged and can't be opened", or that it can't check it. Drag personafix to the Applications folder,
then run this in the Terminal and open the app again:

```sh
xattr -dr com.apple.quarantine /Applications/personafix.app
```

It takes away the mark that macOS puts on downloads, for this one app, so that macOS no longer checks it. You have to do it again after
installing a newer version. Nobody has tried this with personafix on a Mac yet; if it doesn't help,
[tell us](https://github.com/dmcbane/personafix/issues).

**Linux** doesn't ask. Make the AppImage executable with `chmod +x` before you start it.

## In short

```sh
git clone https://github.com/dmcbane/personafix.git
cd personafix
make setup
make install
make copy-book-data FROM=oldhost:Projects/personafix
make game-data
make dev
```

Leave out `copy-book-data` if you have no other machine with corrections of your own. Most people don't. For SR6, put
your PDFs in place before `make game-data`, see [below](#from-scratch).

## 1. Tools

| Needed for | What |
|---|---|
| Everything | [Rust](https://rustup.rs/) stable, [Node.js](https://nodejs.org/) LTS, make, bash, git |
| The app | [System libraries for Tauri](https://v2.tauri.app/start/prerequisites/), listed by system in [CONTRIBUTING](https://github.com/dmcbane/personafix/blob/main/CONTRIBUTING.md) |
| Reading SR6 PDFs | python3 and poppler (`sudo apt-get install poppler-utils`, `brew install poppler`) |
| `make copy-book-data` | rsync, and ssh to the other machine |

`make setup` installs Rust if it is missing, and says how to get Node.js. Open a new shell after it has
installed Rust. `make install` then fetches the Node dependencies.

The `make` commands need a shell with make and bash. Linux and macOS have both, or offer them with their developer tools. On Windows
use one that brings them, such as MSYS2; that way is not tried regularly.

## 2. Game data

The app reads rules data from `game_data.db` in the top folder. It holds content of the books, so neither
it nor its sources in `vendor/` are in the repository: Git ignores both.

### Where it comes from

| Folder in `vendor/` | What | How it gets there |
|---|---|---|
| `chummer5a`, `ChummerGenSR4` | Data files of the Chummer projects, at fixed commits. Required | `make game-data` fetches them |
| `chummer6e` | The SR6 fork of Chummer. No game data is made from it; `make check-sr6-book` compares the books with it if it is there | `make chummer6e-data` fetches it |
| `6e-books` | Your own SR6 PDFs | You put them there |
| `sr6-book` | SR6 entries read from those PDFs | `make game-data` reads them, or you copy them |
| `sr4-book/corrections`, `sr5-book/corrections`, `sr6-book/corrections` | Corrections and additions made by hand | **Only by copying.** Nothing can make them again, so keep a backup |

### What you get without private files

SR4 and SR5 work with what `make game-data` fetches by itself. Without the optional files the game data is still made, but has less in it:

- No SR4 corrections: some qualities, powers and ware have no effect, and there are no SR4 opponents, no table for light
  and weather, and no [priorities](sr4-priorities.md).
- No SR5 corrections: there are no SR5 opponents, no team maneuvers and no table for light and weather, and only the IC of
  the core rulebook.
- No `sr6-book`: there is no SR6.
- `sr6-book` without its corrections: misprints and values that can't be read stay as they are, and many
  effects are missing.

[The game master's screen](game-master.md) says how to enter such things from your own books. `game_data.db` holds content of
the books, so don't pass it on: everybody makes their own.

### From scratch

1. If you have the private files on another machine, copy them first. This takes the three `*-book` folders
   but not the PDFs. A file that is newer here is kept.

   ```sh
   make copy-book-data FROM=oldhost:Projects/personafix
   ```

   `FROM` is the other checkout, as `host:path` or as a folder, such as one on a USB drive. It warns about
   a folder that isn't there.

2. If `sr6-book` wasn't among them, put your PDFs in `vendor/6e-books/` under exactly these names:

   - `Shadowrun_Sixth_World_Core_Rulebook_City_Edition_Hong_Kong.pdf` (required)
   - `Shadowrun_Sixth_World_Companion_(Core_Character_Rulebook).pdf` (required)
   - `Shadowrun_Firing_Squad_(Core_Combat_Rulebook).pdf` (optional)

3. Make the file:

   ```sh
   make game-data
   ```

   It fetches the Chummer data, reads the PDFs, and writes `game_data.db`. What is in `vendor/` already
   isn't fetched or read again, so it is safe to repeat. At the end it lists what was missing.

### Making it anew

```sh
make rebuild-game-data
```

Do this after you change a correction or update personafix. It uses what is in `vendor/`, fetches nothing,
and starts from an empty file, so entries that are gone from the sources are gone from the result. The new
file takes the place of the old one only once it is complete. If the app is open, close it and start it again.

To renew a source as well:

| What changed | Do this |
|---|---|
| The PDFs, the SR6 extractor or the SR6 corrections | `make extract-sr6-book`, then `make rebuild-game-data` |
| The commits in `tools/chummer_data.sh` | Delete that project's folder in `vendor/`, then `make game-data` |

Don't delete all of `vendor/`: your PDFs and corrections are in there.

### Checking it

```sh
make game-data-status    # which sources are there
make test-all            # all Rust tests, needs all of vendor/ and game_data.db
```

## 3. Start the app

`make dev` starts it from the source. To install it like any other program, build an installer:

```sh
make build
```

The installers are then in `target/release/bundle/`: `.AppImage` and `.deb` on Linux, `.dmg` on macOS, `.msi` and `.exe` on Windows.

The app looks for `game_data.db` in the folder with the source, also when it is installed. If you move that folder, or install the
app on a computer where it wasn't built, show it the file once:

1. Create or open a campaign.
2. Under **New Character**, open **Game data not found — using built-in data**.
3. Click **Browse** and choose `game_data.db`.

A green line then says how much was loaded and from where. This campaign uses that file from then on, also after a restart, so leave
it where it is. New campaigns begin with the file that you chose last.

**Use another file…** beside the green line changes it for this campaign; the others keep theirs. While a campaign's file is gone, for
example with a drive, the app uses another one that it knows, and says so.

If your game master sent you a [player package](player-guide.md#1-set-up-your-campaign) with game data, you don't need to do any of this.

### Updating

```sh
git pull
make install
make rebuild-game-data
make dev               # or make build, and install it again
```

If you chose a copy of `game_data.db` somewhere else, the app keeps using that copy: replace it with the new file.

Campaigns from older versions are brought up to date when they are opened, and an older app may not read them afterwards. Make a
[backup](characters-and-files.md#backups) first.

### Optional: texts from your own books

`make extract-texts` lets the app show what your own PDFs say about a thing, see [Your own books in the app](book-texts.md). Opening the PDFs themselves needs no such step.

## 4. All commands for game data

| Command | What it does |
|---|---|
| `make game-data` | Everything: fetch, read, write |
| `make rebuild-game-data` | Write the file anew from `vendor/` |
| `make game-data-status` | List the sources, changes nothing |
| `make copy-book-data FROM=…` | Copy the private files from another checkout |
| `make chummer-data` | Only fetch the Chummer data |
| `make chummer6e-data` | Fetch the SR6 fork, for `make check-sr6-book` alone |
| `make extract-sr6-book` | Only read the SR6 PDFs |
| `make migrate` | Only write, on top of what the file has: old entries can stay. `GAME_DATA=path` writes elsewhere |

## If something goes wrong

- **`vendor/… is missing`** from `rebuild-game-data`: run `make game-data`, which fetches it.
- **A fetch broke off:** the next run takes the half-fetched folder for a complete one. Delete that
  project's folder in `vendor/` and run `make game-data` again.
- **`UNREAD` lines while reading the PDFs:** those values couldn't be read, usually as there are no
  corrections. `make game-data` carries on without them.
- **`Correction not applied`:** a correction no longer fits what was read from the PDF, often as the PDF is
  another printing. Nothing is written until you change or remove that correction.
- **The app says that the game data isn't found:** see [Start the app](#3-start-the-app).
