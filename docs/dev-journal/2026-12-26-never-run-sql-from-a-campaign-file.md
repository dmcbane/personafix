# Never run SQL that comes from a campaign file

**Symptom.** Found in review, before release. To delete a character, the trigger that keeps the ledger append-only has to go
for a moment. The first version read its text from `sqlite_master` and ran that text again afterwards.

**Root cause.** A `.srx` file is passed around, so anybody can write what its schema says. That text could have been any
statement, also one that attaches and writes other files.

**Fix.** The trigger is made again from a constant in `commands/deletion.rs`, and a test compares it with migration 00001.
Campaign files are opened with `trusted_schema` off. The same goes for ids: a copied or crafted file can have the ids of
another, so copies on a hub belong to campaign, path and character together.
