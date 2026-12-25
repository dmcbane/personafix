# SR4 Essence totals, and gear that cost nothing

**Symptom:** SR4 characters with both cyberware and bioware showed too little Essence. Magic never
dropped when Essence did. Gear priced by rating cost 0¥, and augmentations were never paid for.

**Root cause:**
- The June audit saw that single bioware prices are stored as they apply, and concluded nothing is
  halved. SR4 halves a *total*: cyberware and bioware are added up separately and the smaller
  counts half. SR5 doesn't.
- SR4 second-hand ware costs 1.2 times the Essence, not SR5's 1.25.
- The panels read prices with `parseFloat(cost) || 0`, which turns `Rating * 1000` into 0.

**Fix:** `calculate_essence` in `sr4.rs`, `Essence::special_loss`, and `personafix_data::shop::quote`,
which returns an error instead of a price it can't work out. The rules engine adds up belongings.

**How it was found:** Chummer saves the Essence total in every `.chum` file. 391 of the 398 samples
now match (`sr4_oracle.rs`); before, the 52 with both kinds of ware didn't. Check rules against saved
totals before writing down that they are right.
