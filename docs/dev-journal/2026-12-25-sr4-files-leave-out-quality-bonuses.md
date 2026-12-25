# SR4 files leave out quality bonuses

**Symptom.** Imported SR4 characters had no bonuses from qualities. All attribute checks passed, so
nobody noticed; comparing dice pools showed it.

**Cause.** Chummer SR4 writes `<bonus></bonus>` for every quality and puts the result in
`<improvements>`. We compile bonuses from the item's own `<bonus>`, so there was nothing to compile.
It also keeps the skill chosen for an implant in `<location>`, not `<extra>`.

**Fix.** `items::fill_bonus` takes a missing bonus from the catalogue. That exposed a second
problem: an SR4 `<value>` already includes raised minimums (vampires get +2 Agility), and the
sheet adds them again, so the importer now subtracts them.

**Follow-up.** An oracle only covers what it compares. For a new kind of number, first look for a
saved total to compare it with; `sr4_oracle.rs` lists what is known to differ, and why.
