---
layout: default
title: personafix
---

<div class="hero">
  <img src="logo.png" alt="personafix — Shadowrun Character Management">
  <p class="hero-tagline">Because every street sam needs a clean override.<br>Create and manage characters with a suite of tools that make "becoming someone else" easy.</p>
</div>

<div class="nav-bar">
  <a href="setup.html">Set it up</a>
  <a href="campaign-guide.html">Run a campaign</a>
  <a href="player-guide.html">Play</a>
  <a href="https://github.com/dmcbane/personafix">Source Code</a>
  <a href="https://github.com/dmcbane/personafix/blob/main/CHANGELOG.md">Changelog</a>
</div>

<!-- First release: remove from here -->
<div class="notice" markdown="1">

**This is the first release (0.150.2). Before you try it:**

- **Not tried by hand on a Mac.** The installers for Windows and Linux have been tried and work. On macOS only the automatic tests have run.
  The viewer for your own book PDFs has only been used on Linux.
- **On Linux you need a system from 2022 or later,** such as Ubuntu 22.04 or Debian 12.
- **On a Mac you need an Apple chip** (M1 or later). There is no installer for Intel Macs.
- **Windows will probably warn you,** because the installers aren't signed. Only open ones from the
  [releases page](https://github.com/dmcbane/personafix/releases) of this project.
- **macOS may refuse to open the app** and say that it "is damaged". That's because it isn't signed either.
  [What to do then](setup.md#opening-the-installers).
- **The rules data of the books isn't included.** You [make it yourself](setup.md#2-game-data) from the source, or open the player package that your game
  master sends you, if it has the data in it.

Something doesn't work? [Tell us](https://github.com/dmcbane/personafix/issues), with your system and what you did.

</div>
<!-- to here -->

## What is personafix?

personafix is a desktop app for Linux, macOS and Windows that builds, plays and manages Shadowrun characters. It supports 4th, 5th and 6th Edition
in a single app, checks the rules while you build, and works out the sheet for you.

It works offline and needs no account. A group that wants to read each other's characters can run a small server of its own.

## Start here

| You want to | Read |
|---|---|
| Install it on a new machine | [Setting up a new machine](setup.md) |
| Run a game: make a campaign, invite players, lead a session | [Running a campaign](campaign-guide.md) |
| Join a game: make a character, play and advance it | [Playing with personafix](player-guide.md) |
| Know which copy of a character counts, make backups, move to another computer | [Where characters live](characters-and-files.md) |
| Run the group's server | [The online hub](hub.md) |

Installers are on the [releases page](https://github.com/dmcbane/personafix/releases). The setup guide explains how to get the game data, and how
to build the app from its source.

## How a group uses it

1. **The game master makes a campaign**, chooses the edition and sets the house rules.
2. **Everybody agrees who keeps the characters:** each player on their own computer, or the game master for all.
3. **Players make their characters**, or bring them from Chummer.
4. **If the group has a hub**, the game master invites the players there, and they send copies of their characters to read.
5. **At the table**, players use the play view, and the game master the screen for the group, the place and the fight.
6. **Afterwards**, karma, nuyen and purchases go into the character's history.

**The real character is always in one campaign file, on one computer.** What is on a hub, printed or exported is a copy. A copy on the hub only
changes when its player sends it again.

## Features

### Making characters
- **SR4** — Build Points or karma, and priorities with the table from your own book
- **SR5** — priorities, Sum to Ten, karma or life modules
- **SR6** — priorities, point buy or a life path, with data from your own books
- **Your table's rules** — house rules, a choice of books, custom data, and an editor for entries of your own
- **Chummer characters** — read and written for SR4 and SR5

### In a session
- **Players** — damage, Edge, Initiative, dice, weapons and ammunition, magic and resonance, the Matrix, vehicles and drugs
- **Game masters** — the group side by side, the order of a fight, opponents, light, weather and noise, hosts with IC, maneuvers of a team, and chases

### Between sessions
- **Career history** — every change is an entry, and the sheet is worked out from them anew
- **Downtime** — learning, contacts, reputation, a calendar and lifestyles
- **Sheets** — PDF, HTML and text, also from [templates of your own](own-sheets.md)
- **Your own books** — your PDFs [inside the app](book-texts.md), at the page of a quality, weapon or spell
- **Virtual tabletops** — FoundryVTT for all editions, Roll20 for SR5 and SR6
- **[Plugins](plugins.md)** that a group writes for itself
- **[Seven languages](translations.md)** — English, German, French, Spanish, Japanese, Brazilian Portuguese and Chinese

Phones and tablets are [planned](mobile-plan.md), with Android first. There will be no web version.

## Game data

The books' content isn't part of personafix. The setup makes a file with it on your computer: SR4 and SR5 from the data files of
ChummerGenSR4 and Chummer5a, SR6 from your own PDFs. Opponents and a few tables have to come [from your own books](game-master.md#opponents-from-your-books).

## For developers

The rules engine is Rust without any input or output of its own, the app is [Tauri 2](https://tauri.app/) with React and TypeScript, and each campaign is a SQLite
file. [CONTRIBUTING](https://github.com/dmcbane/personafix/blob/main/CONTRIBUTING.md) says how to build, test and send changes.

## Disclaimer

personafix is a fan project. Shadowrun is a registered trademark of The Topps Company, Inc. This project is not affiliated with or endorsed by Topps, Catalyst Game Labs, or any official Shadowrun licensee. Game data is sourced from community-maintained Chummer repositories under their respective licenses.
