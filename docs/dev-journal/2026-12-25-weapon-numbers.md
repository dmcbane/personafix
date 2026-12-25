# Weapon numbers: what the data and the saves don't say

- **Neither edition's saves store a weapon's final numbers.** Saves only prove the bonuses, the
  encumbrance and what fits (`arms_oracle.rs`, `fit_oracle.rs`). The totals are held by worked
  examples in `crates/core/src/engine/arms/tests.rs` and a sweep over every weapon in the data.
- **SR4 ranges came out unnamed.** `ranges.xml` names its entries by `category`, so a `game_data.db`
  made before this change has none and every SR4 weapon lists its range as missing. Fix: `make migrate`.
- **SR4 adds a damage bonus twice** when it is for both the weapon's category and its skill. Chummer
  does the same, so this is on purpose.
