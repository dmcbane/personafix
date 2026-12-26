# Lists of the wrong house rules

**Symptom.** The browser scenario "SR5 A.I." sometimes didn't find "A.I." among the metatypes, though "every book"
was chosen: the list had the five metatypes of the core book.

**Root cause.** The backend offers what the rules leave that `use_house_rules` gave it last. `follow` in
`gameDataStore.ts` returned at once when the same rules were already on their way, so the next question was asked
before they had arrived. Loading the game data could also overtake a change of the rules.

**Fix.** Changes go one after the other, and `follow` waits for the one under way. A scenario in `houserules.mjs`
makes `use_house_rules` slow, which fails every time without the fix.
