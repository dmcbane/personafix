# SR4 character creation: behaviour spec (ChummerGenSR4)

Behaviour description for an independent implementation: accounting, limits, and the creation part of the `.chum` format. "Quirk" marks behaviour that looks unintended; decide deliberately whether to copy it. "UNCONFIRMED" marks what was read or inferred but not verified. Section 6 says which formulas real saves confirm. Citations are `file:line` under `vendor/ChummerGenSR4/Chummer/` unless a path is given. Bonus stacking is in [effects-sr4.md](effects-sr4.md).

Notation: `sum(a..b)` is the sum of the integers a to b, 0 when a > b. "Base" means the bought value before augmentation.

## 1. Budgets, options and limits

### 1.1 Starting a build
| | BP | Karma |
|---|---|---|
| Default budget | 400 | 750 |
| Nuyen cap, in points | 50 | 100 |
| Nuyen per point | 5,000 | 2,500 |
| Free knowledge pool | (base INT + base LOG) x 3 | 0, unless the option is on (same formula) |
| Initiation tab | Only if something enables it | Whenever MAG or RES is enabled |

- Budget range is 0 to 5,000. Maximum Availability defaults to 12. A settings file holds the preferred method, budget and Availability; the method that is not the preferred one falls back to 400 or 750. (frmSelectBP.cs:38-40, 63-118; frmSelectBP.Designer.cs:48; clsOptions.cs:858-860)
- "Ignore rules" is a per-character flag meant for GMs and NPCs. It lifts every edit-time limit in 1.3 and 1.4 and the whole career gate in section 4.
- **Freestyle:** a budget of 0 means "count up" with no overspend check. It applies to a non-critter BP build with 0 BP, or any Karma build with 0 Karma (frmCreate.cs:98). The displayed total is the larger of points spent and a minimum: 2 x primary attribute cost, less 2 x metatype BP under Karma (frmCreate.cs:15384-15390, 16067).
- New critters start as BP, budget 0, ignore rules on (frmMain.cs:180-183).
- Budget and Availability can be changed mid-build, but the method cannot. Quirk: this does not re-check limits, and the display refreshes only if the dialog is *cancelled* (frmCreate.cs:3661-3667).

### 1.2 House-rule options (settings file; all off by default)
Defaults: clsOptions.cs:724-860.

| Settings tag | Effect |
|---|---|
| `metatypecostskarma`, `metatypecostskarmamultiplier` (1) | Karma builds pay metatype BP x multiplier. |
| `freekarmacontacts`, `freekarmacontactsmultiplier` (2) | Free contact points = total CHA x multiplier. Despite the tag, applies to both methods. |
| `freecontactsflat`, `freecontactsflatnumber` (0) | Flat free contact points. Both contact options can apply together. |
| `freekarmaknowledge` | Gives Karma builds the free knowledge pool. |
| `exceedpositivequalities`, `exceednegativequalities` | Lift the 35 BP / 70 Karma quality limits. |
| `exceednegativequalitieslimit` | Negative qualities may exceed the limit but refund only 35 BP / 70 Karma. |
| `allowexceedattributebp` | Lifts the half-budget attribute limit. |
| `specialattributekarmalimit` | Karma: Edge, MAG and RES no longer count towards the half-budget limit. |
| `alternatemetatypeattributekarma` | Karma: treats each primary attribute's metatype minimum as 1 when costing it. |
| `unrestrictednuyen` | Nuyen cap becomes the whole budget (1,000 points if the budget is 0). |
| `breakskillgroupsincreatemode` | Skill groups may be broken during creation. |
| `alternatecomplexformcost` | A complex form costs the same as a spell, whatever its rating. |
| `esslossreducesmaximumonly` | Essence loss lowers only the MAG/RES maximum, not the purchase. |
| `enforcecapacity` (**on**) | Item capacity is part of the career gate. |

Every price in section 2 is itself a setting, under `bpcost` or `karmacost` in `bin/settings/default.xml` (defaults also at clsOptions.cs:787-855). That file matches the code defaults.

### 1.3 Attribute, skill and money limits
- **Half budget, BP:** primary attribute cost <= budget / 2. Edge, MAG and RES never count.
- **Half budget, Karma:** primary + special attribute cost <= budget / 2 + 2 x metatype BP. The metatype allowance applies even though metatypes normally cost no Karma. (frmCreate.cs:3719-3771, 4353-4371)
- Both halve with integer division. Going over reverts the last step.
- **One attribute at maximum:** a primary attribute cannot reach its natural maximum while another primary attribute is there. Edge, MAG and RES are exempt, as are attributes with maximum 0. Violations drop to maximum - 1. (frmCreate.cs:3706, 14886-14903)
- **Skill caps:** one skill at 6 and the rest at 4 or less, *or* two at 5 and the rest at 4 or less. Active and knowledge skills are judged separately, each with its own allowance. (frmCreate.cs:4512-4565, 14910-14942)
  - Raising a skill to 6 while one other is at 5 gives 5. Other breaches give 4.
  - Aptitude raises the rating maximum to 7, and 7 counts as "a 6".
  - Quirk: that check looks for exactly 6, so with Aptitude a jump straight to 7 (typed in) is allowed beside one skill at 5. Read from code, not tried.
- **Skill groups:** maximum 4, or 6 with ignore rules or once created (clsCharacter.cs:2356-2360).
- A group is unavailable if Uneducated, Uncouth or Infirm doubles any skill in it. Quirk: the three are applied in that order and each overwrites the last. (frmCreate.cs:490-503)
- **Nuyen points:** at most the larger of the stored cap and the `nuyenmaxbp` bonus, which doubles under Karma. Born Rich therefore gives 60 BP or 120 Karma. Ignore rules raises the cap to 100,000. (clsCharacter.cs:5041-5069; frmCreate.cs:16199-16203)
- **Availability** is checked only at the career gate (section 4).

### 1.4 Quality and other limits
| Limit | BP | Karma | Notes |
|---|---|---|---|
| Positive qualities + martial arts | 35 | 70 | Martial arts count 5 BP (10 Karma) per rating, even if their price is changed. |
| Negative qualities + enemies | 35 | 70 | |
| Enemies alone | 25 | 50 | |

- These limits are fixed numbers, not settings (frmCreate.cs:5315-5357, 7051-7100, 7655-7749). Under Karma, quality BP is doubled before comparing.
- Left out of the limits: metatype qualities, and those whose data says `contributetolimit` = no (Drake, True Drake, all Infected, Sapient Education). Those last still cost points. (clsUnique.cs:1445-1478)
- SURGE Changeling classes widen both limits and change the totals (2.4).
- Enemy limits price each point at 1 BP or the *quality* multiplier, not the contact price, and include enemies marked free. Quirk: adding an enemy ignores existing enemies' group ratings. (frmCreate.cs:4760-4980, 5518-5539)

| Item | Limit |
|---|---|
| Spells | 2 x the better of Spellcasting and Ritual Spellcasting, + spell-limit bonuses |
| Complex forms | 2 x base LOG, + complex-form-limit bonuses. Each form's rating is at most RES, or its own maximum if lower |
| Bound spirits; registered sprites | Base CHA each. Services owed <= Summoning / Compiling rating, and at most 10 |
| Spirit / sprite Force | Set to MAG (the magician share for mystic adepts, or total MAG by option) or RES; not chosen |
| Bonded foci | Count <= total MAG; combined Force <= 5 x total MAG |
| Adept power level | Total MAG, unless the power has its own maximum |
| Martial art | Rating 1 to 4; 1 advantage per rating; 2 maneuvers per rating across all arts |
| Initiation / submersion grade | Total MAG / RES |
| Free metamagics or echoes | 1 per grade; further ones cost Karma |
| Contact | Loyalty 1 to 6, Connection up to 6, plus four group ratings |

Sources: frmCreate.cs:5071-5090, 5219, 5291-5313, 5566-5591, 5681-5742, 5970-5977, 7211-7218, 7288-7356, 8031-8080, 9206, 13841-13912, 16428-16470. The mystic adept split is a free choice: adept share = total MAG - magician share.

## 2. Costs

Remaining points = budget - all costs below. Negative qualities and enemies are negative costs. All prices are defaults. (frmCreate.cs:15164-16080)

### 2.1 Metatype
- BP: the metatype's `bp` in `bin/data/metatypes.xml`. Karma: 0 unless the option is on.
- **A metavariant's BP replaces the metatype's; it is not added** (frmMetatype.cs:496-507).
- Human 0, Ork 20, Dwarf 25, Elf 30, Troll 40. Attributes start at their minimum. Shapeshifters must take a metavariant (default Human).

### 2.2 Primary attributes
Let v = base value, m = total minimum, M = total maximum, where the totals are the metatype limits plus `min`/`max` bonuses.

| Method | Cost |
|---|---|
| BP | 10 x (v - m), **plus 15 if v = M**, M > 0 and m is not M. The last point therefore costs 25. |
| Karma | 5 x sum(m+1..v). No surcharge at maximum. |
| Karma, alternate option | 5 x sum(2..v-m+1) |

(frmCreate.cs:14947-15047)

### 2.3 Edge, Magic, Resonance
Same formulas as 2.2, including the +15 at maximum under BP. MAG and RES count only when enabled. A special attribute at 0 costs 0 BP. Essence loss does not affect Edge.

For MAG/RES, two different Essence figures are used:

| Figure | Formula | Use |
|---|---|---|
| Penalty P | ceiling(Essence at special start + `essencemax` bonuses - current Essence) | Cost |
| Maximum reduction | metatype Essence maximum - floor(current Essence), if positive | Lowers the MAG/RES maximum |

- Essence at special start is 6 throughout creation. It is reset to current Essence only when MAG or RES is enabled in career mode (clsCharacter.cs:63, 3361, 3462).
- They agree for ordinary implants. (clsCharacter.cs:3549-3589, 3701-3710; frmCreate.cs:16227-16238)
- When P is not 0, the MAG/RES minimum becomes 0 (clsUnique.cs:580-593). While building, `value` is what remains *after* the loss, so the player still pays for the lost points:
  - BP: 10 x (v + P - 1), plus 15 if v equals the reduced maximum.
  - Karma: 5 x sum(2..v+P).
- Example: MAG 4 left after losing 1 costs 40 BP, the same as MAG 5 with no loss.
- With `esslossreducesmaximumonly`, P is 0 for cost, and the minimum is 1 (0 if the loss consumes the whole maximum). Quirk: that last test uses the MAG maximum even for RES.
- Quirk: a quality that changes Essence directly also changes P. Infected characters (Essence -1) have P = 1 and pay for a lost point. True Drakes (Essence +2) have P = -2 and are undercharged: 10 x (v - 3) under BP, 5 x sum(1..v-2) under Karma. Derived from the code and data; no reconciled save covers it. UNCONFIRMED. (frmCreate.cs:15052-15159)

### 2.4 Qualities, contacts, enemies, martial arts, nuyen
| Item | BP | Karma |
|---|---|---|
| Quality (negative ones have negative BP) | quality BP | 2 x quality BP |
| Contact | Connection + Loyalty + group rating | 2 x that sum |
| Enemy | refunds the same sum | refunds 2 x the sum |
| Martial art, per rating | 5 | 10 (5 x quality multiplier) |
| Maneuver | 2 | 4 |
| Nuyen, per point | 1 | 1 |

- Group rating = membership + area of influence + magical resources + Matrix resources.
- Contacts marked free cost nothing. Free contact points (1.2) reduce contact cost to no less than 0, and are doubled under Karma.
- Metatype qualities cost nothing. A quality can be marked free, which stores its BP as 0.
- SURGE: `freepositivequalities` is subtracted from the positive cost, and `freenegativequalities` (stored negative) from the negative total, each doubled under Karma. Class I is 10 and -5, Class II 20 and -10, Class III 30 and -15.
- **35-point refund option:** if qualities plus enemies are below -35 BP (-70 Karma), the excess is taken back. Quirk: the enemy part adds a running subtotal per enemy, so two or more enemies are over-counted. (frmCreate.cs:15256-15382)
- Restricted Gear, In Debt and Born Rich are ordinary qualities with bonuses. In Debt adds its nuyen on top of bought nuyen.

### 2.5 Active skills and groups
| Item | BP | Karma |
|---|---|---|
| Skill at rating r | 4r | 4 + 2 x sum(2..r) |
| Points above 6 | double price | double price |
| Group at rating r | 10r | 10 + 5 x sum(2..r) |
| Specialisation | 2 | 2 |

- Sources: frmCreate.cs:15405-15456 (groups), 15458-15640 (skills).
- Rating 7 costs 32 BP or 72 Karma.
- Skills held in a group cost nothing individually.
- **Uneducated** doubles Technical Active, **Uncouth** Social Active, **Infirm** Physical Active: ratings only, not specialisations.
- Exotic skills never pay for a specialisation; that field holds what the skill is for.
- **Broken groups** (option on): let k be the lowest rating among the group's skills. The group is charged as a group at k, and each member is refunded k ratings at the normal price. (frmCreate.cs:15424-15453, 15491-15608)
  - Breaking sets the group rating to 0 and gives each skill the old group rating.
  - Quirk: under Karma the 10-point new-group cost is charged even when k is 0.
  - Quirk: the refund is never doubled for Uneducated, Uncouth or Infirm.

### 2.6 Knowledge skills
Points needed, T: for each skill, its rating (twice for Academic and Professional if Uneducated), less 1 for a Language of rating 1+ with the Linguistics power, plus specialisation (1 under BP, 2 under Karma).

- **BP:** cost = 2 x max(0, T - pool).
- **Karma, no pool (default):** each skill of rating r >= 1 costs 2 + sum(2..r), plus 2 for a specialisation. Linguistics waives the first 2 of a Language. Native languages are stored at rating 0 and cost nothing.
- **Karma with the pool option:** T leaves out specialisations. If T <= pool, everything is free, specialisations included. Otherwise charge full cost, then refund `pool` points, cheapest first: every skill's rating 1, then every rating 2, and so on.
- Quirks: under Karma, Uneducated affects T but not the price. `effects-sr4.md` says it doubles the karma cost of Academic and Professional skills; that is true only in career mode (frmCareer.cs:4274-4276). With the pool option, an Uneducated character's inflated T could exceed the real ratings and never finish refunding. UNCONFIRMED. (frmCreate.cs:15632-15743)

### 2.7 Magic and Resonance
| Item | BP | Karma |
|---|---|---|
| Spell (needs the magician flag) | 3 | 5 |
| Spirit or sprite, per service | 1 | 2 |
| Complex form at rating r | r | 2 + sum(2..r) |
| Skillsoft complex form | r | 1 x r |
| Program option (unrated counts as 1) | 1 per rating | 2 per rating; 1 for skillsofts |
| Bonding a focus | Force | Force x multiplier |
| Bonded stacked focus | sum of Forces | sum of each Force x its multiplier |

| Karma multiplier | Foci |
|---|---|
| 1 | Symbolic Link, and any unrecognised name |
| 2 | Sustaining |
| 3 | Counterspelling, Banishing, Binding, Weapon, Infusion |
| 4 | Spellcasting, Summoning |
| 6 | Anchoring, Centering, Masking, Shielding, Divining, Dowsing |
| 8 | Power |

- The focus kind is the stored name up to the first " (". Names saved in another language may fall through to 1. UNCONFIRMED.
- A focus also costs nuyen as gear. Unbonded foci cost no points.
- **Adept powers** cost power points, not BP or Karma. Available = total MAG (adept share for mystic adepts) + bonuses. Each power costs rating x points per level x discount: 1, less 0.25 for Adept's Way, less 0.25 for a geas. A power flagged `doublecost` that lifts an attribute above its natural maximum adds, undiscounted, points per level x the smaller of the excess and the power's rating. **Overspending is shown but never blocked.** (clsUnique.cs:5293-5358; frmCreate.cs:16078-16113)
- **Initiation or submersion**, grade g: ceiling((10 + 3g) x f), where f is 1, less 0.2 for a group, less 0.2 for an ordeal. Extra metamagic or echo: 15. Group membership (MAG only): 5. The same numbers are charged under BP if initiation is enabled. (clsUnique.cs:8220-8239; frmCreate.cs:16038-16063)
- Quirk: with both discounts, floating-point error appears to round grade 5 up to 16 instead of 15, and grade 10 to 25 instead of 24. Reproduced in Python only; UNCONFIRMED in Chummer.

### 2.8 Nuyen balance
Available = points x nuyen per point + `nuyenamt` bonuses. Spent = total cost of cyberware and bioware, armor, weapons, gear, lifestyles (monthly cost x months) and vehicles. (frmCreate.cs:16823-16861)

## 3. Save format

A `.chum` file is UTF-16 little-endian XML with a byte-order mark; the root is `character`. Booleans are `True`/`False`. **No point costs are stored.** Recompute them, using the settings file named in `settings`. (clsCharacter.cs:226-696)

### 3.1 Build fields
| Element | Meaning |
|---|---|
| `buildmethod` | `BP` or `Karma`. Missing means BP. |
| `bp` | BP budget. 0 for Karma builds. |
| `buildkarma` | Karma budget. 0 for BP builds. |
| `nuyenbp`, `nuyenmaxbp` | Points spent on nuyen (either method), and the cap before bonuses. |
| `nuyen`, `karma` | Career balances; normally 0 until created. |
| `maxavail` | Maximum Availability. Missing in the oldest saves. |
| `knowpts` | Free knowledge pool; derived. |
| `created` | True once in career mode. |
| `ignorerules`, `iscritter` | Written only when True. |
| `overridespecialattributeessloss` | Written only when True. Set in career mode. Quirk: it changes the MAG/RES minimum, but the creation form's cost ignores it. |
| `metatype`, `metavariant`, `metatypecategory`, `metatypebp` | `metatypebp` already holds the metavariant's BP if there is one. |
| `magenabled`, `resenabled`, `magician`, `adept`, `technomancer`, `critter`, `initiationoverride` | Feature flags. `critter` is only the critter-powers tab; `iscritter` marks an actual critter. |
| `uneducated`, `uncouth`, `infirm` | Cost-doubling flags. |
| `essenceatspecialstart` | Default 6. Values above the Essence maximum are divided by 10 on load, to repair an old bug. |
| `totaless`, `magsplitadept`, `magsplitmagician`, `tradition`, `stream` | Essence is derived. The splits appear only for mystic adepts. |
| `initiategrade`, `submersiongrade`, `groupmember` | |
| `appversion`, `gameedition`, `settings` | Often missing. A `gameedition` other than `SR4` is refused. |

### 3.2 Collections
| Path | Fields that matter for cost |
|---|---|
| `attributes/attribute` | `name`, `metatypemin`, `metatypemax`, `metatypeaugmax`, `value`, `totalvalue` (derived) |
| `skillgroups/skillgroup` | `name`, `rating`, `ratingmax`, `broken` |
| `skills/skill` | `name`, `skillgroup`, `skillcategory`, `grouped`, `rating`, `knowledge`, `exotic`, `spec` |
| `qualities/quality` | `name`, `extra`, `bp`, `qualitytype` (Positive/Negative), `qualitysource` (Selected / Metatype / MetatypeRemovable), `contributetolimit` |
| `contacts/contact` | `connection`, `loyalty`, `membership`, `areaofinfluence`, `magicalresources`, `matrixresources`, `type` (Contact/Enemy), `free` |
| `spells/spell` | one entry each |
| `foci/focus` | `name`, `rating`, `gearid`. Only bonded foci are listed. |
| `stackedfoci/stackedfocus` | `bonded`, `gears/gear/rating` |
| `powers/power` | `rating`, `pointsperlevel`, `discounted`, `discountedgeas`, `doublecost` |
| `spirits/spirit` | `services`, `force`, `bound`, `type` (Spirit/Sprite) |
| `techprograms/techprogram` | `category`, `rating`, `programoptions/programoption/rating` |
| `martialarts/martialart`, `martialartmaneuvers/martialartmaneuver` | `rating`; one entry each |
| `initiationgrades/initiationgrade` | `res`, `grade`, `group`, `ordeal` |
| `metamagics/metamagic` | `paidwithkarma` |
| `improvements/improvement` | see 3.3 |
| `expenses/expense` | career log |

Very old files hold qualities as plain text without a `name` child, and Chummer rebuilds them from data (clsCharacter.cs:1085-1104). None of the sample saves do.

### 3.3 Attribute totals from a save
Use enabled improvements whose `improvementttype` (three t's) is `Attribute` and whose `improvedname` is the abbreviation, or the abbreviation + `Base`. **A missing `enabled` means True.**

1. Augmentation = `aug` x `rating` for each, combined by the stacking rules in effects-sr4.md sections 1.3 and 3. The `Base` channel and custom improvements are added on top. `val` is not used for attributes.
2. Maximum = `metatypemax` + sum of (`max` x `rating`), at least 0. Minimum uses `min` the same way, at least 1 (0 for critters or when `metatypemax` is 0).
3. Augmented maximum = maximum + floor(maximum / 2) + sum of (`augmax` x `rating`). Edge, MAG and RES leave out the half. The stored `metatypeaugmax` is not used.
4. Meat total = `value` + augmentation.
5. For BOD, AGI and STR, if there are n top-level cyberware items of category `Cyberlimb` with a non-empty `limbslot`: total = floor((sum of limb values + (6 - n) x meat total) / 6). Above 6 limbs, divide by n and leave out the meat. A limb's value is 3, or its Customized rating, plus its Enhanced rating. The settings can change the limb count or exclude one slot. (clsUnique.cs:490-535; clsEquipment.cs:4058-4136)
6. Cap at the augmented maximum. The floor is 1, or 0 for Edge, for MAG/RES with an Essence penalty, when `metatypemax` is 0, or when `critter` is True.

Improvements include the MAG/RES reductions from Essence loss and any encumbrance, as they stood at save time. Creation and career mode both store Essence loss as a negative `max` (frmCreate.cs:16234-16238; frmCareer.cs:21364-21369), as do 163 of the 170 saves that have one. The other 7 use a negative `aug`; see section 6.

**Created characters with Essence loss:** `value` for MAG/RES includes the lost points, and `totalvalue` only drops through the lowered maximum. The rating Chummer displays is `value` - P (frmCareer.cs:21371-21405).

## 4. Entering career mode

The player ticks "created" and saves; a yes/no prompt warns that this is final. Then these are checked (frmCreate.cs:19556-20099, 20211-20223).

**Blocking errors**
| Check | Condition |
|---|---|
| Points | Remaining < 0. Skipped in freestyle. |
| Nuyen | Balance < 0 |
| Essence | Below 0.01, unless the metatype's Essence maximum is 0 |
| Tradition / stream | Magician without a tradition; RES enabled without a stream |
| Availability | More items above the maximum than Restricted Gear allows (1, 2 or 3) |
| Capacity | Any item over capacity, if `enforcecapacity` is on |

- **Ignore rules skips all of them, without any message.** The Karma warning below still appears.
- Availability counts each offending item and plugin once. Plugins whose Availability starts with "+" are skipped, since they feed the parent's, as are accessories and mods included with a weapon or vehicle. Quirk: weapons mounted directly on a vehicle (not through a mod) and underbarrel weapons are not checked. (frmCreate.cs:19640-19940)
- **Not re-checked:** half budget, one attribute at maximum, skill caps, quality and enemy limits, and counts of spells, complex forms, spirits and foci. These are enforced only while editing, so a save can break them and still pass. Adept power points are never enforced.

**Warnings**
- Karma builds with more than 5 left: "you will lose the extra", yes/no. No cancels.
- Unspent BP and unspent nuyen give no warning.

**What carries over** (frmCreate.cs:20134-20189)
| | Rule |
|---|---|
| BP | Nothing. |
| Karma | More than 5 left: career Karma becomes 5. Quirk: 1 to 5 left is never assigned, so it is lost. |
| Nuyen | The leftover is lost except as a bonus: career nuyen = (lifestyle dice total + bonus) x lifestyle multiplier. Bonus = floor(leftover / 100), at most 3 x the number of dice. |

- The player types in the dice total. The lifestyle with the highest *multiplier* is used; a character with none is given Street.

| Lifestyle | Dice | Multiplier |
|---|---|---|
| Street | 1 | 10 |
| Squatter | 2 | 20 |
| Low | 3 | 50 |
| Middle | 4 | 100 |
| Full Immersion | 4 | 100 |
| High | 4 | 500 |
| Luxury | 4 | 1,000 |

**Changes made to the character**
- MAG and RES `value` each rise by the Essence penalty, because career mode stores them before the loss (frmCreate.cs:17820-17827). For creation cost, a created save's MAG must have P subtracted first.
- Any group with a member whose rating differs from the group's is marked `broken` (frmCreate.cs:20189-20201). In created saves, `broken` does not mean it was broken by choice.
- "Starting Karma" (if above 0) and "Starting Nuyen" expense entries are added (frmCreate.cs:17802-17843).
- An optional backup copy is saved first.
- Quirk: answering No to the Karma warning still runs the nuyen roll and the group breaking.

## 5. Survey of `bin/saves` (398 files, all parsed)

| Field | Counts |
|---|---|
| `buildmethod` | BP 333, Karma 65 |
| `created` | False 261, True 137 |
| Method and created | BP/False 256, BP/True 77, Karma/False 5, Karma/True 60 |
| `ignorerules` | True 375, missing 23 |
| `appversion` | missing 333, 453: 25, 439: 10, 434: 9, 456: 9, 455: 7, 441: 5 |
| `bp` / `buildkarma` | 400 BP: 329; 750 Karma: 64; budget 0: 5 (4 BP, 1 Karma) |
| `maxavail` | 12: 362, missing 36 |
| Magician / adept / technomancer | 32 / 17 / 2 |

| Metatype | Count |
|---|---|
| Human | 159 |
| Elf | 64 |
| Ork | 62 |
| Troll | 54 |
| Dwarf | 50 |
| Centaur | 2 |
| Dog | 2 |
| Naga, Cheetah, Jaguar Shapeshifter, Great Western Dragon, Spirit of Fire | 1 each |

| Tier | Files | Budget meaningful? |
|---|---|---|
| `examples/` archetypes, rules on, 400 BP | 16 | **Yes**; all spend exactly 400 |
| `SR4 Contacts`, rules on, 400 BP | 7 | Partly; 41 to 206 BP unspent |
| `The Way of the Samurai`, 750 Karma, ignore rules | 5 | Partly; have contacts and nuyen, 68 to 187 Karma unspent |
| Critters (`iscritter`), budget 0 | 5 | No |
| Other sourcebook NPCs, ignore rules | 365 | No; 400 or 750 is just the default |

97 of the 375 ignore-rules saves overspend by these formulas. An importer should not reject a save for being over budget when `ignorerules` is True.

Thinly covered in the samples: one enemy, one paid metamagic. No stacked foci, program options, skillsoft complex forms, free contacts or group members. `essenceatspecialstart` never appears.

## 6. Verification

Nuyen has since been checked too: see `costs-sr4.md`.

The formulas in section 2 were run over every save with a script.

**Confirmed**
- **BP:** all 16 `examples` total exactly 400.
- **Free knowledge pool:** matches `knowpts` in 398 of 398.
- **Attribute totals (3.3):** match `totalvalue` in 4,364 of 4,378. The 14 misses are MAG and RES (disabled) on seven Runner's Companion contacts. They store Essence loss as `aug` and a total of 1 where the current rule gives 0. They have no `appversion`, so an older release is likely but UNCONFIRMED.
- **Karma carryover (indirect):** 12 created Karma saves with more than 5 left hold 5 Karma, and all 47 overspent ones hold 0. One save disagrees; see below.

**Street Shaman** (`examples`, created False, Troll, 400 BP)
| Item | Working | BP |
|---|---|---|
| Metatype | Troll | 40 |
| Primary attributes | BOD 5 and STR 5 at minimum: 0. AGI 3, REA 3: 20 each. INT 4, LOG 4, WIL 4: 30 each. CHA 4 at its maximum of 4: 30 + 15 | 175 |
| Special | Edge 2: 10. MAG 5: 40 | 50 |
| Qualities | Magician 15, Mentor Spirit 5; Combat Paralysis -20, Gremlins -5 | -5 |
| Contacts | (1+2) + (2+2) | 7 |
| Groups | Sorcery 3 | 30 |
| Active skills | 22 rating points x 4, + 1 specialisation | 90 |
| Knowledge | 24 needed, pool (4+4) x 3 = 24 | 0 |
| Spells | 4 x 3 | 12 |
| Nuyen | | 1 |
| **Total** | | **400** |

**Technomancer** (`examples`, created False, Human, 400 BP)
| Item | Working | BP |
|---|---|---|
| Primary attributes | 10 + 20 + 30 + 10 + 20 + 40 + 40 + 20 | 190 |
| Special | Edge 2 is the Human minimum: 0. RES 5: 40 | 40 |
| Qualities | 10 + 5 - 20 - 5 | -10 |
| Contacts | (2+2) x 2 | 8 |
| Groups | Cracking 3, Electronics 3, Tasking 4 | 100 |
| Active skills | 8 rating points x 4, + 1 specialisation | 34 |
| Knowledge | 29 + 1 specialisation = 30, pool 30 | 0 |
| Complex forms | ratings total 35 | 35 |
| Nuyen | | 3 |
| **Total** | | **400** |

**Did not match, or not tested**
- **No Karma save reconciles to exactly 750**, so the Karma prices rest on the source, not on a worked total. Troll Samurai comes to 682: attributes 360, Edge 25, group 20, skills 140, knowledge 50, qualities 40 - 80, contacts 24, nuyen 103. The 68 left may simply be unspent.
- That save also breaks the 100-point nuyen cap and the 70 Karma negative limit, which ignore rules permits.
- `Fifty-Eighth Battle Brigade/Standard Officer` works out to 2 Karma left but holds 5. By section 4 it should hold 0. It has two sets of starting expense entries, so it was probably finalised twice.
- Street Shaman and Technomancer have no tradition or stream, so neither would pass the career gate as saved.
- Read from code only, with no reconciled save: ratings above 6, Uneducated/Uncouth/Infirm doubling, broken groups, knowledge overflow, enemies, martial arts, foci, spirits, initiation, Essence loss on MAG/RES, SURGE offsets, every house-rule option, and the nuyen balance.
