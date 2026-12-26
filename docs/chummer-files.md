# Files for Chummer

SR4 characters can be saved as `.chum` for ChummerGenSR4, SR5 characters as `.chum5` for Chummer5a.
There is no such file for SR6: use JSON, which keeps everything and works for all editions.

Pictures, descriptions, notes and what only Chummer needs come back out of a file that was imported.
The test `crates/import-export/tests/files_oracle.rs` imports every character that comes with both
programs, saves it, imports it again and compares all values.

## What a file doesn't have

- **What Chummer works out itself:** the bonuses of things, totals and the loss of Essence. Where a
  character has bonuses that aren't in the file, the app says so when saving: use *Special > Re-apply
  Improvements* in Chummer.
- **Undoing an expense:** the history has all entries, but Chummer can't take the old ones back.
- **Where things are kept:** what was left somewhere is with the character again. The app says so.
- **Bonuses whose source is gone.**
- **House rules, the choice of books and custom data:** Chummer keeps them in files of its own.
- **SR4:** all pictures but the main one, as these files have room for one.
- **SR5:** the color of contacts, and points left over during creation.
- The version of Chummer that wrote the file, and ids that nothing refers to.
