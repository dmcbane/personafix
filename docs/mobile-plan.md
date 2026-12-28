# Phones and tablets: plan for Android and iOS

Status: **decided 2026-12-27** (all six questions below). PE-1 is built and waits for its trial on a real phone. Written 2026-12-26 at version 0.91.0, for backlog items PE-1 to PE-8.
The original plan (phase 3 of the implementation plan) wanted a companion for the table, made with Tauri from the same Rust core and React screens. This plan keeps that and adds what the app has become since.

## Recommendation in short

1. A **companion for play**, not the whole app: read a character, then track damage, Edge, ammunition, karma and nuyen. Creating characters, the editors, plugins and sheet design stay on the desktop.
2. **Android first**, iOS second, from the same code. Android can be built and tried on Linux; iOS needs a Mac.
3. **No public store at first**: an APK for Android, TestFlight for iOS.
4. A first step of a few screens on a real phone before anything else is decided for good.

**Who it is for** (Dale, 2026-12-28): players who look after their own character during a session. Running the session
(fights, opponents, chases, the group) stays on the desktop.

## Decided by Dale, 2026-12-27

| # | Question | Recommendation | Why |
|---|---|---|---|
| 1 | Companion or everything? | **Companion** | Most screens are built for a wide window and a mouse. |
| 2 | How does it reach people? | **APK to start** | See "Stores" below. |
| 3 | Is there a Mac and an iPhone or iPad to test on? | **Answered 2026-12-27: no.** iOS waits; needed before it starts | Xcode only runs on macOS. A hosted macOS machine can build, but looking for a fault without a Mac is slow. |
| 4 | Who may change a character when it is on two devices? | **One device at a time**: hand it over and take it back | Simple and safe. Merging both histories can come later. |
| 5 | How does it get there? | **As a file first; through the hub afterwards** | Works without a server. The hub holds read-only pictures of characters today, so moving editable ones is new work on it. |
| 6 | Before or after the web version (phase 2)? | **Answered 2026-12-27: there will be no web version** | A phone at the table is of more use than a second way to work at a desk. |

## A page from the hub (added 2026-12-27)

The web version of the first plan (accounts, Axum, Postgres, Next.js) would not help a phone app: that one has the rules
and its files on the phone, and the hub already moves characters. But the hub is a web server, so it could serve a small page itself.

| | App on the phone | Page from the hub |
|---|---|---|
| iPhone | Mac, Apple's paid programme | Any browser |
| Installing and updating | APK, TestFlight | Nothing; updated with the hub |
| Without a connection | Yes | No, or only what was loaded |
| Needs a hub | No | Yes, and one the phone can reach |
| Certificate | The app checks the hub's own one | Browsers warn about it; needs a domain and a real certificate |
| Who has the character | The player | To change anything, the hub must hold the character itself, not a picture of it as today |

**Recommendation:** the app on Android as planned, and no web version. Reading characters on an iPhone through a page from
the hub is a cheap addition after PE-7, if nobody wants to pay for Apple's programme. Tracking play on that page is a
bigger step, since the hub would then keep the real character.

## What the present app means for a phone

- **Core and data** (`crates/core`, `crates/data`): pure Rust and SQLite. Expected to build for both; not tried.
- **Files.** The dialogs return content addresses on Android and `file://` addresses on iOS, not paths, and can't pick folders ([Tauri](https://v2.tauri.app/plugin/dialog/)). SQLite can't open a content address. So a `.srx` is copied into the app's own folder, used there, and exported again. The dialogs of the desktop are called in about a dozen places. Opening a `.srx` from mail or a file manager is supported ([Tauri](https://v2.tauri.app/learn/mobile-file-associations/)).
- **Own folder.** `own_file` uses `dirs::data_dir()`. On phones the folder has to come from Tauri.
- **Game data.** `game_data.db` (about 15 MB) isn't in the repository or in releases, and must not be. The phone gets it the way the desktop does: from its user. Reading a character without it should work as far as the hub's snapshots already do.
- **Hub.** Connection and keys are plain Rust. Keys belong in the Android Keystore and the iOS Keychain there. Characters from a hub are laid out in a child process that can be stopped; **iOS apps can't start one**. The phone needs a view of its own for them, in HTML and with the same limits.
- **Sheets as PDF.** Typst should build, but costs size and memory. Leave it out at first.
- **Plugins.** Apple forbids apps to "download, install, or execute code which introduces or changes features" (2.5.2), and allows plug-ins only under the terms of 4.7 ([guidelines](https://developer.apple.com/app-store/review/guidelines/)). Leave plugins out on phones. A character that uses one still opens, with its data untouched.
- **Screens.** 148 component files, hardly any of which adapt to a narrow window. New screens for the companion are cheaper than bending all the old ones. Store, translations and number formats can be shared.
- **Interruptions.** A phone may end the app at any moment. Every change is already written to the ledger at once; half-typed input isn't kept.

## The trial (PE-1), 2026-12-28

The companion is the same Tauri project as the desktop app, with a short list of commands and screens of its own
(`apps/desktop/src/phone`). Sheets as pages, plugins, the hub and files of Chummer aren't compiled into it.

| | Release build in the emulator (x86_64, Android 16) | Real phone |
|---|---|---|
| Size of the APK | 33 MB for one kind of processor, of which 30 MB are the Rust library | |
| Start until the first screen | 0.7 s the first time, then 0.2 to 0.3 s | |
| Memory with a character open | 98 to 108 MB (PSS) | |

An emulator on a desktop computer is faster than a phone, so the last column decides. Tried there: choosing a file with
Android's own picker, a copy in the app's folder with the original unchanged, SR4 and SR5 characters, back gesture, being
ended in between, a file that is no campaign. Not tried: SR6 characters, other makers' phones, tablets.

- The project is made for Android 7 and later, which is what Tauri needs.
- Android's backup of the app is off, so no character leaves the phone unasked. Until PE-2 has an export, the desktop's file is the backup.
- `make apk` builds it (tools: JDK 17, Android SDK 36 with its NDK, Rust's Android targets). The result has to be signed.
- Before an APK goes to anybody else: the Rust library holds paths of the computer that built it, with the login name.
  Build it in CI or remap the paths (`--remap-path-prefix`), and sign it with a permanent key.

## Stores

- **Shadowrun is somebody else's.** Apple's 5.2.1 rules out protected material without permission, and Google has similar rules. A public store entry needs a neutral name and pictures, no book data, and a careful look at the rights first. This is the main reason to start without stores.
- **Android outside the store.** Google is introducing verified developers: since 2026-09-30 in Brazil, Indonesia, Singapore and Thailand for participating stores, in 2027 everywhere. A free account for hobbyists covers up to 50 devices; the full one costs $25. Unregistered apps then need a special setting or ADB ([Google](https://developer.android.com/developer-verification)).
- **iOS.** Apps installed with a free account stop after 7 days, on at most 3 devices ([Apple](https://developer.apple.com/support/compare-memberships/)). Anything lasting needs the paid developer programme. To check before paying: the yearly price (believed to be $99) and how long a TestFlight build runs (believed to be 90 days).

## Steps

Each ends with something that can be tried on a real phone.

| Item | What | Done when |
|---|---|---|
| PE-1 | **Trial on Android.** Tools set up, core and data built for it, one screen lists and shows a character from a `.srx`. | It runs on a phone; size, start time and memory are written down here. Go or no-go. |
| PE-2 | **Files on phones.** Copy in, export, open from other apps, own folder, game data. | A campaign goes from desktop to phone and back with nothing lost, also after the app was ended in the middle. |
| PE-3 | **Reading.** Character list, sheet in sections, search, both orientations, tablet, large text, screen reader, five languages. | One character of each edition can be read without sideways scrolling at 360 px. |
| PE-4 | **Play.** Damage, Edge, ammunition, spirits and sprites, karma, nuyen, undo of the last entry as a new entry. | An evening can be tracked with one hand and arrives in the ledger on the desktop. |
| PE-5 | **Handing over.** One device has the character for changes; the others show that and only read. | Two devices can't both change it unnoticed; a lost phone can be overruled. |
| PE-6 | **iOS.** The same on iPhone and iPad, files in the Files app, signing, TestFlight. | PE-2 to PE-5 pass on a real device. |
| PE-7 | **Hub on phones.** Invitation as a QR code, keys in the system's store, reading and sending; handing over through the hub. | A player gets a character onto the phone through the hub, plays an evening and hands it back; the game master is at a desktop. |
| PE-8 | **Release.** Builds in CI (Android on every change, iOS for tags), signing keys as secrets, a guide; stores only if decided. | Others can install and update it. |

## Risks

- The trial (PE-1) may show that the web view or the size is a problem on older phones. Tauri needs at least Android 7; a newer lowest version is sensible.
- Tests in the browser don't show what a phone does. Each step needs a real device.
- Rules of both stores change; check them again when PE-8 starts.
