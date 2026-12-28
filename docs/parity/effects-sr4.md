# SR4 `<bonus>` effects: behaviour spec (ChummerGenSR4)

Behaviour description for an independent implementation. "Chummer quirk" marks behaviour that looks unintended; decide deliberately whether to copy it. "UNCONFIRMED" marks what was not verified.

## 1. Shared mechanics

### 1.1 Lifecycle
- Applying a `bonus` block creates a set of **improvements**, each owned by a (source kind, source id) pair. Each has: type, target name, value, unique group, exclude string, add-to-rating flag, enabled flag (starts on), and for attributes four numbers (min, max, augmented value `val`, augmented max `aug`).
- Cancelling any player prompt rolls the whole application back.
- Removing the owner removes all its improvements. Removal also turns off MAG/RES, tabs, Black Market, Uneducated, Uncouth and Infirm if nothing else grants them, subtracts granted initiation/submersion grades, and reverts Adapsin cyberware grades if Adapsin is gone. Quirk: the "granted elsewhere" test ignores other grants from a source with the same id.
- Equipping creates an item's improvements and unequipping removes them (armor cascades to its equipped mods and gear; gear cascades to children). Foci apply only when also bonded; bonded stacked foci apply their member foci's bonuses. A previously stored selection is fed back as the forced value.
- The enabled flag is toggled only from the improvements UI (custom improvements and their groups). No wireless or conditional-bonus concept was found.

### 1.2 Values and Rating
- A value containing `Rating` or an attribute abbreviation (BOD AGI REA STR CHA INT LOG WIL EDG MAG RES) is evaluated as an XPath arithmetic expression: abbreviations become the current augmented totals, `Rating` becomes the owner's rating, and the result is **floored**. It is resolved once, at creation, not live.
- `FixedValues(a,b,c)` picks the entry at position Rating (1-based). Otherwise the text must be an integer.
- Rating passed in: cyberware/bioware, gear, adept power, complex form and program option use their own rating; quality, spell, martial art advantage and armor use 1; metamagic/echo use the initiate/submersion grade when added; critter power uses its stored selection if numeric, else 0 with the selection as forced value. Quirk: armor mods get 1 on some code paths and the mod rating on others.

### 1.3 Precedence and `unique`
`unique="X"` on `<bonus>` puts that block's improvements in group X. A `precedence="N"` attribute, only where noted in the table, replaces the group with `precedenceN`. There is no single stacking rule.

- **`unique` ignored** (always ungrouped, so sources add): `nuyenmaxbp`, `movementpercent`, `swimpercent`, `flyspeed`, `freepositivequalities`, `freenegativequalities`, `freespiritpowerpoints`, `adeptpowerpoints`, `armorencumbrancepenalty`, `skillwire` (two sources sum), `restricteditemcount`, `judgeintentions`, `composure`, `memory`, `concealability`, `drainresist`, `notoriety`, ESS via `specificattribute` (and the untabled `essencemax`, `flypercent`, `liftandcarry`, `fadingresist`, `spelllimit`, `complexformlimit`, `initiation`, `submersion`).
- **Fixed group, `unique` ignored:** `initiativepass`, `matrixinitiativepass`, `damageresistance`; flags `smartlink`, `softweave`, `adapsin`, `sensitivesystem`.

| Where | Rule |
|---|---|
| Generic totals (CM, initiative, IP, essence, nuyen, etc.) | Sum of ungrouped values + highest of each group. If any `precedence1` exists, the result is instead the sum of the `precedence1` values. If any `precedence0` exists, the result is instead the highest `precedence0` (beats 1). |
| Attribute `val` | Same outcome. `affectbase` entries are a separate channel with the same rule, added on top. |
| Attribute `min`/`max`/`aug` | Plain sums; `unique` and precedence ignored. |
| Skill dice pool | See below. |
| `applytorating` skill bonuses | Plain sum; `unique` ignored. |

- User-created ("custom") improvements are totalled separately and added afterwards: ungrouped sum + highest per group, no precedence override.
- **Skill dice pool:** `unique` is honoured for bonuses on the exact skill (not exotic skills), its category and its linked attribute; same-named groups are shared across those three, highest wins. Skill-group and exotic-skill bonuses and Enhanced Articulation always add. Then the highest `precedence2` is added on top; then `precedence1` (sum) replaces the whole total; then `precedence0` (highest) replaces it. Quirk: grouped custom skill bonuses contribute 0.
- **Raw sums that ignore `unique`:** reach, unarmed DV, weapon-category DV, unarmed AP on Unarmed Attack, essence-cost multipliers.

### 1.4 Order, repeats and selections
- Tags are processed in a fixed order, not document order. Selecting tags run in this order, so the last one present wins: text, restricted, skill, skill group, attribute, swap attribute, spell, mentor, paragon, side, sprite, weapon.
- Only these may repeat (all instances are read): `specificattribute`, `specificskill`, `skillcategory`, `skillgroup`, `skillattribute`, `weaponcategorydv`, `spellcategory`, and the children of `enabletab`. For others only the first instance counts.
- A `select*` tag asks the player, or takes a **forced value** without asking (`selectmentorspirit`, `selectparagon` and `selectsprite` always ask for their main pick). The answer goes into one "selected value" slot; each later `select*` overwrites it. The owning item stores it (Extra, or Location for cyberware side), shows it in parentheses, and feeds it back as the forced value on re-application. Some callers also append it to the source id.
- Sibling tags do not read the selection, except through mentor/paragon choices.

## 2. Families

### Attributes
| tag (count) | payload | effect | stacking / notes |
|---|---|---|---|
| `addattribute` (408) | `name`,`min`,`max`,`aug`,`val` | Enables MAG or RES. | Only `name` is read; the four numbers are ignored here (limits come from the metatype's own fields). Names other than MAG/RES do nothing. |
| `specificattribute` (154) | `name` (opt. `@precedence`), `val`, `min`, `max`, `aug`, `affectbase` | `val` adds to augmented value; `min`/`max` shift natural limits; `aug` shifts augmented max. | `affectbase` routes to the base channel; quirk: its `min`/`max`/`aug` then do not reach the limit totals. `max` written `N-natural` means N minus metatype max. `name`=ESS instead adds integer `val` to starting Essence. INI is a valid target. |
| `selectattribute` (9) | repeated `attribute` (whitelist) or `excludeattribute`; `min`,`max`,`val`,`aug`,`affectbase` | As above on the chosen attribute. | MAG/RES offered only if enabled. With no numbers (e.g. Attribute Boost) it only records a power-to-attribute link. Adept power cost: rating x points per level x discount. For double-cost powers, if the linked attribute's base value (plus `affectbase`) already exceeds its natural maximum (metatype max + `max`), add one extra per-level cost for each point of excess, at most rating times. |

### Skills
| tag (count) | payload | effect | stacking / notes |
|---|---|---|---|
| `specificskill` (135) | `name`, `bonus`, `max`, `applytorating` | `bonus` to that skill (dice pool, or rating if `applytorating`=yes). `max` raises rating maximum (base 6). | Exotic skills are matched as "Name (Spec)". Quirk: `@precedence` is read from the element of the *first* `specificskill` and applied to all. |
| `skillgroup` (14) | `name`, `bonus`, `exclude`, `applytorating` | Every skill in the group. | `exclude` is a substring test against skill name (rating bonuses also test category). |
| `skillcategory` (24) | `name`, `bonus`, `exclude`, `applytorating` | Every skill in the category. | `exclude` substring test on skill name. |
| `skillattribute` (15) | `name` (opt. `@precedence`), `bonus`, `exclude`, `applytorating` | Every skill linked to that attribute. | Matches the skill's original linked attribute, even if swapped. |
| `skillarticulation` (2) | `bonus` | Enhanced Articulation: skills in "Physical Active" linked to BOD/AGI/REA/STR. | Always adds. |
| `selectskill` (14) | one filter of `@skillgroup`, `@skillcategory`, `@excludecategory`, `@limittoskill`; `val`, `max`, `applytorating` | Chosen skill gets `val` and/or `max`. | With neither, only the selection is recorded. |
| `selectskillgroup` (2) | `@excludecategory`; `bonus`, `applytorating` | Chosen group gets `bonus`. | `excludecategory` text is stored as the exclude string. |
| `swapskillattribute` (1) | opt. `attribute` whitelist | Player picks BOD/AGI/REA/STR; skills linked to it use WIL/LOG/INT/CHA respectively. | |
| `skillwire` (7) | value | Skillwire rating. | A soft counts if its raw rating exceeds the natural rating. Activesoft result = min(soft rating, skillwire total); others = full rating. Chummer quirk: the capped result can be *below* natural (natural 3, soft 4, wires 2 gives 2). Gear softs must be equipped. |
| `skillsoftaccess` (7) | empty | Lets skillsofts apply even without skillwires. | Chummer quirk: without skillwires, an Activesoft rated above natural gives 0. |
| `adeptlinguistics` (1) | empty | First point of each Language knowledge skill is free. | |
| `uneducated` (3) | empty | Double BP/karma cost: Technical Active, and Academic/Professional knowledge. | Knowledge karma is doubled only in career mode; at creation see [creation-sr4.md](creation-sr4.md) 2.6. |
| `uncouth` (1) | empty | Double cost for Social Active (skills and their improvement). | |
| `infirm` (1) | empty | Double cost for Physical Active. | No effect on defaulting was found for these three. |

### Combat, armor, damage
| tag (count) | payload | effect | stacking / notes |
|---|---|---|---|
| `armor` (28) | `b`, `i` | Adds ballistic / impact armor after worn-armor selection. | Generic totals rule. |
| `softweave` (1) | empty | Encumbrance load is reduced by min(worn armor rating, STR). | Quirk: the impact calculation decides which of the two to use by comparing the *ballistic* rating with STR. |
| `armorencumbrancepenalty` (1) | value (negative) | Subtracted from the (negative) encumbrance penalty, so `-Rating` reduces the penalty. | Applied to each of the ballistic and impact penalties; no clamp at 0. |
| `reach` (144) | value | Added to every melee weapon's reach. | Raw sum. |
| `unarmeddv` (4) | value | Added to Unarmed Attack DV. | Raw sum. |
| `unarmeddvphysical` (2) | empty | Unarmed Attack does Physical damage. | Flag. |
| `unarmedap` (1) | value | Added to Unarmed Attack AP. | Raw sum. Weapons of category Cyberware also add the generic total. |
| `weaponcategorydv` (26) | `name`, `bonus` | DV bonus for weapons of that category (also "Cyberware <name>") or using that skill. | Raw sum. Quirk: counts twice when both category and use-skill match, or when the category is "Cyberware <name>" and any use-skill is set. |
| `smartlink` (4) | empty | Smartgun weapons get +2 pool (Automatics, Exotic Ranged, Heavy Weapons, Longarms, Pistols). | Flag; does not stack. |
| `throwstr` (1) | value | Added to STR for Throwing Weapons damage. | |
| `throwrange` (1) | value | Added to STR for Throwing Weapons range. | |
| `damageresistance` (14) | value | Added to BOD for the damage-resistance pool and BOD-threshold quality prerequisites. | Always grouped as `damageresistance`: highest only. |
| `concealability` (6) | value (negative is better) | Added to concealability of items. | |

### Initiative and condition monitor
| tag (count) | payload | effect | stacking / notes |
|---|---|---|---|
| `initiative` (16) | value | Adds to Initiative score. | Quirk: the data's `@precedence` is never read; only bonus-level `unique` applies. |
| `initiativepass` (205) | value | Extra initiative passes. | Always grouped as `initiativepass` (bonus `unique` ignored): highest only. |
| `initiativepassadd` (2) | value | Extra passes on top of `initiativepass`. | Stacks. |
| `conditionmonitor` (40) | `physical`, `stun`, `threshold`, `thresholdoffset`, `overflow` | Extra boxes; boxes per -1 wound penalty (base 3); penalty-free boxes; extra overflow boxes. | `threshold`/`thresholdoffset` honour `@precedence`. |

### Magic and resonance
| tag (count) | payload | effect | stacking / notes |
|---|---|---|---|
| `drainresist` (3) | value | Added to the Drain resistance pool. | |
| `spellcategory` (48) | `name` (opt. `@precedence`), `val` | Spellcasting dice for that spell category. | Generic rule per category (foci use `precedence0`: highest only). Matching specialization adds 2 separately. |
| `selectspell` (6) | `@category` filter | Records a chosen spell name. | No numeric effect. |
| `adeptpowerpoints` (1) | value | Added to MAG-derived adept power points. | |
| `freespiritpowerpoints` (1) | value | Added to free spirit power points (EDG, or MAG by option). | Spirit-dependent; Ally Spirits do not use it. |
| `quickeningmetamagic` (1) | empty | Unlocks quickening spells in career mode. | Flag. |
| `selectmentorspirit` (1) | empty | Player picks a mentor spirit (`mentors.xml`) and up to two choices. The mentor's `bonus`, then each choice's `bonus`, are applied to the same owner. | Choices marked `set="2"` form the second list. A choice bonus receives the choice name as forced value; the name is noted on its last improvement. |
| `selectparagon` (1) | empty | Same as mentor, from `paragons.xml`. | |
| `livingpersona` (13) | `response`, `signal`, `firewall`, `system`, `biofeedback` | Modifies technomancer living persona (section 3). | |
| `selectsprite` (2) | empty | Player picks a sprite type; it is added to the selectable sprite list. | |

### Matrix
| tag (count) | payload | effect | stacking / notes |
|---|---|---|---|
| `matrixinitiative` (4) | value | Adds to matrix initiative of non-technomancers. | |
| `matrixinitiativepass` (8) | value | Extra matrix passes. | Always grouped as `matrixinitiativepass`: highest only. For RES characters, gear-sourced ones are ignored. |
| `matrixinitiativepassadd` (7) | value | Extra matrix passes. | Quirk: stored as the *same type* as `matrixinitiativepass`; normally ungrouped, so it adds to the grouped highest. |

### Social, money, qualities, limits
| tag (count) | payload | effect | stacking / notes |
|---|---|---|---|
| `notoriety` (26) | value | Adds to calculated Notoriety. | |
| `composure` (1) | value | Added to Composure (WIL+CHA). | |
| `judgeintentions` (2) | value | Added to Judge Intentions (INT+CHA). | |
| `memory` (2) | value | Added to Memory (LOG+WIL). | |
| `lifestylecost` (12) | percent | Lifestyle monthly cost multiplier. | Summed percentages. |
| `basiclifestylecost` (1) | percent | Same, standard lifestyles only. | Added to the above. |
| `nuyenamt` (6) | value | Added to starting nuyen. | |
| `nuyenmaxbp` (1) | value | Cap on BP spent on nuyen becomes max(configured cap, value). Doubled for karma build. | Not additive with the base cap; ignored under the unrestricted-nuyen option. |
| `blackmarketdiscount` (5) | empty | Allows marking purchases for a 10% discount. | Flag. |
| `restricteditemcount` (3) | value | Number of items allowed above maximum availability at creation. | |
| `selectrestricted` (1) | empty | Player picks an item; stored as a "restricted" record. | No consumer found. |
| `selectweapon` (1) | empty | Player picks an owned weapon (free text if no character); recorded as text. | |
| `freepositivequalities` (3) | value | Subtracted from positive quality cost and positive-limit total. | |
| `freenegativequalities` (3) | value (negative) | Subtracted from negative quality total, so `-5` removes 5 from both gain and limit use. | |

### Essence and augmentation cost
Multiplier values are percentages (90 = 0.90). Each family contributes (value/100 - 1); contributions add, they do not compound.

| tag (count) | payload | effect | stacking / notes |
|---|---|---|---|
| `cyberwareessmultiplier` (3) | percent | Cyberware essence cost. | Added with grade, suite and discount modifiers. Genetech categories ignore character modifiers. |
| `biowareessmultiplier` (2) | percent | Bioware essence cost. | Same. |
| `basicbiowareessmultiplier` (2) | percent | Extra modifier for bioware of category "Basic". | Same. |
| `sensitivesystem` (1) | empty | Cyberware (not bioware) essence cost doubled. | |
| `cyborgessence` (1) | empty | Essence is fixed at 0.1. | Flag. |
| `adapsin` (1) | empty | Unlocks Adapsin ware grades. | Flag. |
| `genetechcostmultiplier` (1) | percent | Nuyen cost of bioware in "Genetech..." categories. | A resulting multiplier of 0 becomes 1. |
| `transgenicsgenetechcost` (1) | percent | Extra cost modifier for "Genetech: Transgenics". | Adds to the above. |

### Movement
| tag (count) | payload | effect | stacking / notes |
|---|---|---|---|
| `movementpercent` (6) | percent | Walk and run each += floor(value x pct/100). | Summed. Not applied to fly/swim entries. |
| `swimpercent` (4) | percent | Same for an existing swim speed; grants none. | |
| `flyspeed` (8) | value | If no natural fly speed: positive grants Fly N; negative grants Fly = walk and run x abs(N). | Summed. |

### Enable, grant, player input
| tag (count) | payload | effect | stacking / notes |
|---|---|---|---|
| `enabletab` (690) | repeated `name`: `magician`, `adept`, `technomancer`, `critter`, `initiation` | Enables that capability/tab. | Reference-counted by owner. |
| `selecttext` (225) | empty | Free-text prompt; recorded as text. | |
| `selectside` (17) | empty | Player picks Left or Right; becomes the item's location. | No improvement created. |

### Vehicle mod bonuses (not improvements)
Read directly from the mod. Except `devicerating` and `improvesensor`, only installed mods not included in the base vehicle count.

| tag (count) | payload | effect | stacking / notes |
|---|---|---|---|
| `handling` (7) | integer | Added to handling. | Sum. |
| `body` (1) | integer | Added to body. | Sum. |
| `speed` (8) | fraction | speed += base x value per mod. | Result rounded up, floor 0. If total armor exceeds both body and stock armor, 20% of base is removed. |
| `accel` (8) | fraction, or `+w/+r` | With `+`: add absolute walk/run amounts (`Rating` allowed). Otherwise walk/run += base x value. | Same rounding and armor penalty. |
| `devicerating` (2) | integer | Added to device rating (all mods, no installed filter). | Floor 1. |
| `improvesensor` (1) | empty | Swaps the vehicle's sensor package one size up (Microdrone, Minidrone, Small, Medium, Large Drone, Vehicle, Extra-Large Vehicle); removal swaps one down. | Applied on add/remove of the mod. |

Data mismatch: the samples `accel` `-5/-5` (no `+`) and `speed` `-15` do not fit the forms above; `-15` would clamp speed to 0 and `-5/-5` would not parse as a number. Intended meaning UNCONFIRMED.

### Supported by code, not in the tag samples
`essencemax`, `flypercent`, `liftandcarry` (STR+BOD), `fadingresist`, `spelllimit` (spell cap = 2 x skill + value), `complexformlimit` (cap = 2 x base LOG + value), `initiation`, `submersion` (add grades), `ignorecmpenaltystun`, `ignorecmpenaltyphysical` (zero that track's wound penalty).

## 3. Computed totals (in order)

**Attribute augmented value**
1. Base value + attribute `val` total + `affectbase` total.
2. AGI/BOD/STR with cyberlimbs: replace with the floored average over limb slots (configured limb count and excluded slot); missing limbs count at the value from step 1.
3. Cap at augmented maximum. Floor at 0 for critters, EDG, attributes with metatype max 0, or MAG/RES with essence loss; otherwise 1. Cyberzombie MAG is always 1.

**Limits**
- Minimum: metatype min + `min` sum (floor 1, or 0 for critters and metatype max 0; essence loss can force MAG/RES to 0).
- Maximum: metatype max + `max` sum, floor 0.
- Augmented max: EDG/MAG/RES: maximum + `aug` sum. Others: maximum + floor(maximum/2) + `aug` sum.
- Essence loss appears as a `max` reduction on MAG and RES equal to (starting ESS - floor(current ESS)).
- Armor encumbrance appears as negative `val` on AGI and REA, one set each for ballistic and impact (they add).

**Skill pool** (rating > 0)
1. Rating (possibly replaced by skillsoft) + `applytorating` bonuses.
2. Option: cap that at floor(rating x 1.5).
3. Add dice pool modifiers (1.3), then linked attribute total (after swap; mystic adepts use their magician MAG split).
4. Option: cap at max(20, 2 x (base attribute + base rating)).
5. Add wound modifier.

Rating 0 with defaulting allowed: attribute - 1, plus bonuses only if the option says so, same cap, plus wounds. Without defaulting: 0. A skill with rating maximum 0 cannot default. Final floor 0.

**Armor** (ballistic and impact separately)
1. Best equipped non-"+" armor (Form-Fitting excluded from this pick).
2. If the sum of equipped "+" Clothing exceeds it, use that instead.
3. Add `armor` bonuses.
4. Add equipped non-clothing "+" armor.

**Armor encumbrance**: load = sum of equipped armor ratings (Form-Fitting halved), less SoftWeave. Threshold = BOD x 2 (x 3 with Military Grade); alternate option: BOD x (that multiplier - 1) + STR. If load > threshold: penalty = -ceil((load - threshold)/2), then the encumbrance bonus. Options can disable it entirely or for a single piece.

**Initiative**: INT + REA totals + INI attribute modifiers + `initiative` + wound modifier; cap at metatype augmented INI; floor 0. Passes: 1 + `initiativepass` (highest) + `initiativepassadd`. Astral: 2 x INT + wounds, 3 passes.

**Matrix initiative**: non-technomancer: INT + active commlink response + `matrixinitiative`; technomancer: 2 x INT + 1 + living-persona response bonus. Sprites use metatype minimum INI; AIs, technocritters, protosapients use INT + Response. Then wounds, floor 0. Passes: 1 (technomancer 3) + matrix pass total; AIs, technocritters and protosapients are fixed at 3.

**Condition monitors**
- Physical: 8 + ceil(BOD/2) + `physical` (AIs etc. also + ceil(System/2)).
- Stun: 8 + ceil(WIL/2) + `stun` (AIs etc.: 0).
- Threshold: 3 + `threshold`. Offset: `thresholdoffset`. Overflow: BOD + 1 + `overflow` (AIs etc.: 0).
- Wound modifier (career mode only): a box numbered i on a track carries a mark when i > offset and (i - offset) is divisible by threshold; its value is -(i - offset)/threshold. Each track takes the worst filled mark (0 if ignored); the two tracks add.

**Drain / Fading**: tradition or stream attribute formula on augmented totals + `drainresist` / `fadingresist`.

**Living persona**: Firewall = WIL, Response = INT, Signal = ceil(RES/2), System = LOG, each plus its bonus and then capped at RES. Biofeedback filter rating = CHA + bonus (uncapped).

**Essence**: metatype ESS max + ESS adjustments - (larger of cyberware and bioware totals + half the smaller) - essence holes; then the cyborg override. Essence maximum = ESS max + `essencemax`.

## 4. Source line index (relative to `vendor/ChummerGenSR4/Chummer/`)
| topic | file:line |
|---|---|
| improvement types | clsImprovement.cs:12 |
| generic totals, precedence, custom | clsImprovement.cs:891-1052 |
| value expressions, FixedValues | clsImprovement.cs:1060-1100 |
| `selecttext`, `addattribute`, `enabletab` | clsImprovement.cs:1156-1240 |
| `selectskill`, `selectskillgroup`, `selectattribute`, `swapskillattribute`, `selectspell` | clsImprovement.cs:1274-1566 |
| attribute, CM, persona, skill tags | clsImprovement.cs:1568-1782 |
| armor to quality tags; mentor/paragon | clsImprovement.cs:1785-2131 |
| remaining tags | clsImprovement.cs:2133-2450 |
| removal; creation defaults | clsImprovement.cs:2467-2750, 2767 |
| attribute modifiers and limits | clsUnique.cs:183-483, 564-645 |
| attribute total, cyberlimbs | clsUnique.cs:490-558 |
| attribute swap, skillsoft rating | clsUnique.cs:2120-2299 |
| skill pool | clsUnique.cs:2306-2401 |
| rating and dice pool modifiers | clsUnique.cs:2418-2740 |
| skill costs (uneducated etc.) | clsUnique.cs:3155-3195; frmCreate.cs:15467-15690; frmCareer.cs:4137, 4275; SkillControl.cs:81 |
| spell category pool | clsUnique.cs:4325-4338 |
| adept power cost | clsUnique.cs:5329-5350 |
| drain/fading | clsCharacter.cs:1662, 1688; controllers/clsMainController.cs |
| living persona | clsCharacter.cs:2078-2115 |
| essence | clsCharacter.cs:3550-3710 |
| initiative, matrix | clsCharacter.cs:3716-3876 |
| composure etc., notoriety | clsCharacter.cs:3969-4095 |
| armor, encumbrance | clsCharacter.cs:4495-4855; frmCreate.cs:16185-16196 |
| CM, wounds | clsCharacter.cs:4861-4960; frmCareer.cs:21650-21737 |
| nuyen cap; movement | clsCharacter.cs:5041-5068, 5180-5350 |
| ware essence and genetech cost | clsEquipment.cs:3650-3735, 3825-3855 |
| weapons (conceal, throw, DV, AP, reach, smartlink) | clsEquipment.cs:5543-6600, 6960-7000 |
| lifestyle | clsEquipment.cs:9449-9462 |
| equip handling | controllers/clsMainController.cs:963; frmCareer.cs:17689 |
| vehicle mods | clsEquipment.cs:15118-15805; frmCreate.cs:22373 |
| quality points, restricted count, essence-loss | frmCreate.cs:4771, 5324, 19562-19934, 16228-16237 |

## Corrections from your own books

Chummer's SR4 data has some qualities, powers, ware and armor only in words. What they do can be added in
`vendor/sr4-book/corrections/*.json`, which git ignores; `make migrate` applies them. Each file is a list of

- changes: `{"kind", "id", "field", "from", "to"}`. `from` is what the data has now (`null`: no such field),
  so that a correction the data has caught up with is noticed;
- copies: `{"kind", "copy", "id", "name", "set": {field: value}}`, for an entry that lets the player choose
  between bonuses. It becomes one entry for each choice; give the old one the field `hide`, and characters
  who have it keep it.

`vendor/sr4-book/expected/*.json` says what each one changes on a character; `make test-sr4-book` checks
that, and that none is forgotten. Without the folder the app works as before, without these bonuses.

A Way of an adept has the field `favoredpowers`: `{"": [powers], "name of a list": [powers]}`. The list
under `""` always counts; if there are others, the player picks one. A power is a name, or
`{"name", "choice": [what it may be for]}`. Without the field the app lets any power be cheaper, but never
more than one for every two points of Magic.

Some bonuses are our own, and work in SR5 too: `income` (nuyen every month;
`@job` for pay, which `wages` multiplies: fame), `acidarmor`, `fearresist` (SR4A p. 295,
SR5 p. 397), `contactdiscount` (10% off weapons, armor or vehicles from a contact), `rollwith` (another attribute for a
skill, `unaugmented` without what raises it) and `lookup` (a line on the sheet and in play about what no number has).
SR5 alone has `intimidationresist` (p. 141).
