# Matching Chummer 5's attribute totals

**Symptom:** attributes computed from a character's items differed from the totals Chummer saved.

**Root causes**
- Older files (seen in 5.183) have a `<value>` element and include the metatype minimum in `<base>`.
  Newer ones (5.202) don't. Adding the minimum to an old file makes every attribute too high.
- An effect that raises an attribute's *minimum* also lifts everything bought above it, so Exceptional
  Attribute is worth +1, not just a higher cap.
- Limb count is a house rule that isn't stored in the character file. Bastion and Blindfire only fit
  a count of five; the other limb characters fit six. This is inferred, not recorded anywhere.
- Munin_Career has a -1 INT the player added by hand.

**Fix:** `engine/effects.rs`, `engine/limbs.rs`, and `total()` in the importer. The check is
`crates/import-export/tests/sr5_attribute_oracle.rs`.

**Follow-up:** limb count needs to be a campaign option.
