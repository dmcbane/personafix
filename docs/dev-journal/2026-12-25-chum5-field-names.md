# The `.chum5` importer read fields that real files don't have

**Symptom:** none visible. Imports succeeded and tests passed, but skills came in without names,
groups were gone and every quality was negative.

**Root cause:** the parser's structures were written from guessed names (`type`, `drain`, a skill's
`name`), with `#[serde(default)]` on every field, so a wrong name reads as blank. The test files
were written with the same guesses.

Real files have `qualitytype`, `dv`, `accel`, `improvementsource` (for bioware) and
`improvementttype` (three t's). Active skills have only a `suid`; look the name up. Prices and
Essence are often formulas using `Rating`.

**Fix:** names corrected, old ones kept as aliases. `sr5_build_oracle.rs` now works out each sample's
remaining karma and Essence and compares them with what Chummer saved.

**Follow-up:** when adding a field, check it against `vendor/chummer5a/Chummer.Tests/TestFiles`, not
against a hand-written snippet. Two samples differ for known reasons, listed in the oracle.

## SR5 Essence, worked out from the samples
A quality's percentage is added to the grade's (Used 125 - Biocompatibility 10 = 115%), Adapsin then
scales cyberware by 90%, and each item is rounded to two decimals before adding up.
