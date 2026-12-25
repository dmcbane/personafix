# The browser test filled /run/user

**Symptom:** `the_app_works_in_a_browser` failed after two seconds with "Chrome didn't start … No
space left on device", although the disk had plenty of room. Other runs of the same code passed.

**Cause:** Flatpak keeps the `/tmp` of a sandbox in `/run/user/<uid>/.flatpak/<app>/tmp`, which is
in memory and small. Every run left its Chrome profile there, and
a test that was killed left its browser running as well.

**Fix:** `e2e/browser.mjs` deletes its profile when it closes, deletes profiles of tests that no longer
run when it starts, and starts Chrome with `--die-with-parent`.
