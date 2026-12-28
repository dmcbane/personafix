# CI failed on a message that never shows on the owner's machine

**Symptom.** The first CI run on `main` after a long time failed in "house rules can be translated":
`Can't be translated on rules-SR4: docs/sr4-priorities.md`. All scenarios passed locally.

**Root cause.** The message says that a private table is missing. The machine with the books has the
table, so the message was never on the screen there. It passed the file name as a value, and the
check takes every word on the screen that didn't come through a translation as a mistake.

**Fix.** The file name stands in the translated sentence, as in the other messages of that kind.

**Follow-up.** Whatever says "isn't in the game data" only shows with public data. Before a release that
adds such a message, run the browser scenarios in a copy of the tree whose `vendor/` has only the three
Chummer repositories: `make migrate`, then `E2E_PUBLIC=1 make test-browser`. CI only runs for `main` and
pull requests, so a branch doesn't show it.
