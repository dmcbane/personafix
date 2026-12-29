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

**Fix.** `.gitattributes` makes line endings the same everywhere, and tests guard that and the versions of Tauri.

**Follow-up.** Before a tag, run the workflow "Release" by hand (Actions, or `gh workflow run release.yml`). It
builds and tests on all three systems and makes no release.
