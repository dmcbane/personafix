# A restored backup had everything gained in play twice

**Symptom.** Export a character with a contact added in play to JSON, import it: two contacts. With
items in the ledger (0.60.0) it would have been every purchase too. Found by reading, before release.

**Root cause.** `get_character_db` returns the *projected* base: the stored one with the ledger
already applied. The export wrote that next to the ledger, so the import applied the ledger again.
Ratings hid it, because their events set a value instead of adding to it.

**Fix.** Export `get_character_base_db` (as stored) and mark the file version 2. Version 1 files are
still read: what their ledger adds is taken out of the character first.

**Remember.** `ComputedCharacter.base` is for showing and for exports without a ledger (Chummer).
Anything stored or sent together with the ledger needs the stored base.

## Same day: the timeline sometimes missed the starting nuyen

An e2e test failed about one time in five. It looked like an unlucky starting-nuyen roll, but the
item it bought always cost less than the worst roll. The real cause: the character was shown after it was
saved but before its opening balance was written, so a timeline opened in between was already out of
date. `add_character_db` now writes character and opening history in one transaction, and the timeline
reloads whenever the character changes.
