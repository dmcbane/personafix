# Items inside items: what the saved characters taught us

Belongings are now a tree of items (`crates/core/src/model/items.rs`), each with its own copy of the
game data. Prices are in `engine/prices`, effects in `engine/sheet.rs`. Full rules:
`docs/parity/costs-sr4.md` and `costs-sr5.md`. These are the parts that weren't obvious.

**Attributes off by one or two in SR4 saves.** Not a bonus problem: heavy armor lowers Agility and
Reaction. The penalty depends on Body and Strength, which other bonuses change, so the sheet is
worked out again until nothing changes. If it never settles, that is reported.

**An attribute one lower than the rules give (Munin_Career).** The player had added a bonus by hand.
Those are saved as "custom improvements" and imported as `custom/bonuses` items.

**Money left over differs in 12 of 27 SR5 samples.** Chummer changed its lifestyle formula after
2018, when they were saved. We follow today's rules. The test lists what those should leave, from a
separate script. With the 2018 formula all 27 match, so the item prices are right.

**Free parts.** SR5 weapon accessories, vehicle mods and mounts marked `included` keep a real price
in the file. Other parts that come with an item are free only because their price was saved as 0.

**Customized cyberlimbs** count from the limb's own rating (3), not the metatype's minimum.

**Armor mods** call their highest rating `maxrating`; everything else calls it `rating`.
