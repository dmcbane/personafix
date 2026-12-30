# What only a release build finds

**Symptom.** The first tag ever pushed, `v0.150.0`, made no release. CI was green.

**Root cause.** CI runs on Linux and never runs `tauri build`. The release workflow does both for the first time:

- `tauri build` refuses npm and Rust packages of Tauri with different minor versions. The two lock files had
  drifted apart.
- On Windows, Git checks out text with CRLF. The migrations are embedded, and sqlx compares their checksums, so
  a campaign from a Windows build couldn't have been opened by any other, and the other way round.
- Windows doesn't rename or delete a file that is open. A pool that is only dropped closes its file later, on
  another thread: game data that was refused stayed open and couldn't be deleted. `close().await` it.
- Fonts can say that they have a letter and still be of no use, so looking at what they say isn't enough.
- Some tests used file names with `?`, which Windows doesn't have, or compared paths with both separators.

The first trial then found, on the other two systems:

- The bundle for macOS needs icons of known sizes. Ours were nearly square (126×128), from a picture of 633×641:
  "No matching IconType". Make them with `npx tauri icon public/icon.png --fit contain`.
- Windows most likely takes a write of any size at once, however little the other side reads. So the hub's place for
  a large answer was free again while the answer still lay in memory. The hub now writes in pieces of 64 KiB.
- macOS most likely has a font, LastResort, with a box for every letter there can be. With it no letter seems to be
  missing. It is left out. (Both causes fit what the tests said; neither was looked at on such a computer.)

**Fix.** `.gitattributes` makes line endings the same everywhere, and tests guard that, the versions of Tauri
and the icons.

**Follow-up.** Before a tag, run the workflow "Release" by hand (Actions, or `gh workflow run release.yml`). It
builds and tests on all three systems and makes no release.

**And again (0.150.2).** The release build of `v0.150.1` found two more, though the trial of the same commit was green:

- `ubuntu-latest` had become 26.04. The app built there needs glibc 2.43 and doesn't start on Ubuntu 24.04, and no test
  says so. Linux is now built on 22.04. When GitHub retires that, take the oldest there is, and look at what the
  program needs with `objdump -T … | grep GLIBC`. The build cache is kept per system for the same reason.
- On Windows a new file couldn't be deleted once in a while, and `tempfile` ignores that when it is dropped. The
  database had closed the file, so probably a virus scanner had it open. The app now tries again for two seconds and
  then says so (`patiently` in `player_package.rs`).

A trial now keeps its installers for three days (`gh run download`), so that they can be started before a release.
