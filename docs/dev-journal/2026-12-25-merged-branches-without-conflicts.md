# Two branches merged without a conflict, and were wrong together

**Symptom.** After 0.78.0, 0.79.0 and 0.80.0 all tests passed, yet Essence came back after losing a
quality, the Infected had more Essence than they should, an infected adept had no power points, and
two species had their own traits added to limits twice.

**Root cause.** Each branch kept its rule everywhere it knew of. The other branch had added a new
event, a new source of qualities or a new way to make a character, in files that git merged quietly.

**Fix.** Tests that use a rule of one branch with something new of the other
(`engine/sr6_traits/mod.rs`, `rules/sr6_point_buy.rs`, `rules/sr6_life_path.rs`).

**Follow-up.** When merging, list the new events, sources of qualities and creation methods of both
sides. For each, check Essence that must stay lost, the talent before an infection, limits that are
printed already, and the caps on contacts.
