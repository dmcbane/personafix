# Deleted text stays in a SQLite file

**Symptom.** The hub's server deleted characters with `PRAGMA secure_delete = ON`, yet 2 of about 1,500 random changes
left parts of a deleted character readable in `hub.db`. A test with few rows never showed it.

**Root cause.** `secure_delete` overwrites deleted cells. When SQLite moves rows between pages, it leaves old copies of
them behind in the page, and those aren't overwritten.

**Fix.** The content of each character is a file of its own that is removed, and the small database gets a `VACUUM` after
each deletion or replacement. Deleting a character from a campaign ends with a `VACUUM`, too.
`nothing_deleted_is_left_after_thousands_of_changes` searches all files of the server after random changes.

**Follow-up.** What the disk or file system keeps of removed files is beyond the program; `docs/hub.md` says so.
