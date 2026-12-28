# SR5 character creation: behaviour specification

How Chummer5a accounts for karma, points and nuyen while a character is being built, described
independently for a clean reimplementation. Read from the source at commit `3799b8a19`; line
numbers drift, so treat citations as starting points. `UNCONFIRMED` = not verified in the source.
**Quirk** = what Chummer does looks like a mistake; decide deliberately whether to copy it.

Paths are relative to `Chummer/`. Abbreviations used in citations:

| Short | File |
|---|---|
| CC | `Forms/Character Forms/CharacterCreate.cs` |
| CH | `Backend/Characters/Character.cs` |
| SET | `Backend/Character Settings/CharacterSettings.cs` |
| AT | `Backend/Attributes/Attribute.Core.cs` |
| SK / KS / SG / SS | `Backend/Skills/` `Skill.cs` / `KnowledgeSkill.cs` / `SkillGroup.cs` / `SkillsSection.cs` |
| QU | `Backend/Uniques/Quality.cs` |
| IM | `Backend/Improvements/AddImprovementCollection.cs` |
| MP / MK / LM | `Forms/Character Creation Forms/` `SelectMetatypePriority.cs` / `SelectMetatypeKarma.cs` / `SelectLifeModule.cs` |

Verification status: the Priority and SumtoTen ledger was checked against 27 saved characters
(section 7). **There is no Karma or LifeModule sample**, so those rules come from reading only.

## 1. Budget

### 1.1 The four methods
"Priority methods" below means Priority and SumtoTen. "Karma methods" means Karma and LifeModule.

| | Priority | SumtoTen | Karma | LifeModule |
|---|---|---|---|---|
| Karma budget | `buildpoints` | `buildpoints` | `buildpoints` | `buildpoints` |
| Preset budget | 25 | 25 | 800 | 750 |
| Attribute, special, skill, group points | from rows | from rows | none | none |
| Row choice | a permutation of `priorityarray` | values must total `sumtoten` exactly | n/a | n/a |
| Metatype karma | `karma` of the heritage row | same | metatype `karma` x multiplier | same as Karma |
| Starting nuyen before karma | resources row | resources row | 0 | 0 (modules may add) |
| Free contact points | expression | expression | expression | expression |
| Free knowledge points | expression | expression | expression | expression |

- Every method has one karma pool that starts at `buildpoints` (CC:15059) and is reduced by the
  ledger in section 2. Priority characters simply have a small pool.
- Critters are always accounted as Karma builds whatever the setting says (CH:38805-38826).
- A non-critter, non-LifeModule character with a budget of 0 is "freestyle": the remaining-karma
  display is hidden and overspending karma is not an error (CC:445-452).
- Contact and knowledge pools exist in **all** methods, including the karma methods.

### 1.2 Settings keys

| Key | Standard | Drives |
|---|---|---|
| `buildmethod` | Priority | `Priority`, `SumtoTen`, `Karma`, `LifeModule` |
| `buildpoints` | 25 | the karma pool |
| `qualitykarmalimit` | 25 | separate caps on positive and on negative quality karma |
| `priorityarray` | ABCDE | the letters available, one per category; repeats allowed (e.g. BCDEE, AABCC). Selecting a letter already in use swaps the two categories (MP:114-196, 2487-2580) |
| `prioritytable` | Standard | picks among rows of `priorities.xml` that carry a table name; rows without one apply everywhere |
| `sumtoten` | 10 | required total, with A4 B3 C2 D1 E0 (values from the `priortysumtotenvalues` node, spelled so) (MP:101-111, 1399-1411) |
| `availability` | 12 | highest item availability |
| `nuyenmaxbp` | 10 | most karma convertible to nuyen; `NuyenMaxBP` effects add to it; never below 0; no cap with `unrestrictednuyen` or ignore-rules (CH:39400-39507) |
| `chargenkarmatonuyenexpression` | `{Karma} * 2000 + {PriorityNuyen}` | starting nuyen |
| `nuyenperbpwftm`, `nuyenperbpwftp` | 2000 / 2000 | career "Working for the Man / People" rates. Not used in creation, except that a settings file with no nuyen expression gets one built from `wftm` (SET:3511-3523) |
| `contactpointsexpression` | `{CHAUnaug} * 3` | free contact points (Prime Runner x6), rounded (CH:22867-22888) |
| `knowledgepointsexpression` | `({INTUnaug} + {LOGUnaug}) * 2` | free knowledge points, plus `FreeKnowledgeSkills` effects (SS:3648-3702) |
| `metatypecostskarmamultiplier` | 1 | multiplies metatype karma in the karma methods only |
| `metatypecostskarma` | True | **Quirk:** stored and editable but nothing reads it. Turning it off changes nothing |
| `karmacost/karmacarryover` | 7 | karma kept on entering career mode |
| `nuyencarryover` | 5000 (code default, absent from the presets) | nuyen kept on entering career mode |
| `maxnumbermaxattributescreate` | 1 | natural attributes allowed at maximum (older key `allow2ndmaxattribute` True means 2) (SET:3729-3735) |
| `exceedpositivequalities`, `exceednegativequalities` | False | lift the matching limit check |
| `exceedpositivequalitiescostdoubled` | False | the part over the limit costs double |
| `exceednegativequalitiesnobonus` | False | any number of negatives, but karma gained stops at the limit. Older key: `exceednegativequalitieslimit` (SET:3610) |
| `usepointsonbrokengroups`, `breakskillgroupsincreatemode` | False | section 3.4. **Quirk:** the second name reads backwards. True means *strict*: groups may not be broken (SET:3680) |
| `allowpointbuyspecializationsonkarmaskills` | False | section 3.3 |
| `specializationsbreakskillgroups` | True (code default) | section 3.3 |
| `compensateskillgroupkarmadifference` | False | adjusts one member's karma cost so that a group raised as single skills is not dearer than the group price |
| `reverseattributepriorityorder`, `alternatemetatypeattributekarma` | False | section 3.1 |
| `unclampattributeminimum` | False | lets penalties push an attribute's minimum below 0 |
| `esslossreducesmaximumonly`, `specialkarmacostbasedonshownvalue` | False | how Essence loss touches Magic and Resonance, section 3.1 |
| `priorityspellsasadeptpowers` | False | free spells may pay for mystic adept power points |
| `mysaddppcareer`, `allowinitiationincreatemode` | False | power points may be bought in career; initiation in creation |
| `enableenemytracking`, `enemykarmaqualitylimit` | False / True | enemies give karma; enemies count to the limit |

Limits kept in code but absent from the presets (SET:68, 154-158, 247-259): active and knowledge
rating 6 at creation, 12 in career; one martial art; five techniques.

Preset differences worth testing: Street Level 13/13 karma/limit, availability 10, `nuyenmaxbp` 5;
Prime Runner 35/35, availability 15, `nuyenmaxbp` 25; Point Buy and Life Modules `nuyenmaxbp` 235;
improved sum-to-ten 14 (the German copy says 10, probably a data slip). Shadowrun Missions
Neotokyo changes the two `nuyenperbp` keys but not the expression, so creation stays at 2,000.

### 1.3 `karmacost` values

| Item | Cost | Item | Cost |
|---|---|---|---|
| attribute | 5 | quality (per point) | 1 |
| new / improved active skill | 2 / 2 | new / improved skill group | 5 / 5 |
| new / improved knowledge | 1 / 1 | specialisation, active / knowledge | 7 / 7 |
| spell, ritual, preparation | 5 | complex form | 4 |
| AI program / advanced | 5 / 8 | mystic adept power point | 5 |
| contact, enemy | 1, 1 | spirit service / fettering | 1 / 3 |
| martial technique | 5 | initiation, flat + per grade | 10 + 3 |
| metamagic | 15 | join / leave group | 5 / 1 |

Focus multipliers (per Force): power 6; alchemical, centering, disenchanting, flexible signature,
masking, spell shaping, weapon 3; all others 2. Initiation discounts: 10% each for group, ordeal
and schooling; Resonance ordeal is 20%.

`karmamartialart` is not used: each art carries its own `cost` in `martialarts.xml`, default 7.

### 1.4 Nuyen
- Starting nuyen = the expression with Karma = min(karma spent, cap) and PriorityNuyen = the
  resources row, plus `Nuyen` effects. Effects marked `Stolen` go to a separate pool which only
  pays for stolen gear (CH:39084-39235).
- Remaining = starting nuyen - every purchase - 10,000 per initiation grade taken with schooling.

Resources rows:

| Table | A | B | C | D | E |
|---|---|---|---|---|---|
| Standard | 450,000 | 275,000 | 140,000 | 50,000 | 6,000 |
| Prime Runner | 500,000 | 325,000 | 210,000 | 150,000 | 100,000 |
| Street Level | 75,000 | 50,000 | 25,000 | 15,000 | 6,000 |

### 1.5 Other priority rows

| | A | B | C | D | E |
|---|---|---|---|---|---|
| Attribute points | 24 | 20 | 16 | 14 | 12 |
| Skill / group points | 46/10 | 36/5 | 28/2 | 22/0 | 18/0 |
| Special: Human | 9 | 7 | 5 | 3 | 1 |
| Special: Elf | 8 | 6 | 3 | 0 | - |
| Special: Dwarf | 7 | 4 | 1 | - | - |
| Special: Ork | 7 | 4 | 0 | - | - |
| Special: Troll | 5 | 0 | - | - | - |

- Read the heritage row's `value` (special points) and `karma` (metatype karma) from data. A
  metavariant nested in the row overrides both.
- Special points = heritage `value` + the talent's `specialattribpoints` (MP:1998-2002).
- Metatypes flagged `halveattributepoints` get half the attribute points, rounded down (MP:1763).
- Switching a built character between methods converts levels, with visible defects (Priority to
  Karma turns points into karma levels, MK:507-530; the reverse is greedy, MP:2191-2361). Not worth
  copying.

## 2. The karma ledger
Remaining karma = `buildpoints` - the sum of every row (CC:15056-15910). Negative rows give karma.

| # | Item | Karma |
|---|---|---|
| 1 | Metatype | section 1.1 |
| 2 | Contacts | points over the free pool, 1 each (2.1) |
| 3 | Qualities | life modules + positive - negative (2.2) |
| 4 | SURGE balance | 1 if metagenic positives exceed metagenic negatives by exactly 1 |
| 5 | Attributes, including Edge, Magic, Resonance, Depth | 3.1 |
| 6 | Martial arts | each art's own cost + 5 per technique after the first; arts granted by a quality are free with all their techniques |
| 7 | Skill groups | 3.4 |
| 8 | Active skills and specialisations | 3.2, 3.3 |
| 9 | Knowledge and language skills | 3.5 |
| 10 | Nuyen | karma converted, rounded |
| 11 | Spells, rituals, preparations | 2.3 |
| 12 | Mystic adept power points | 5 each (2.3) |
| 13 | Bonded foci | Force x multiplier (2.4) |
| 14 | Spirits and sprites | services owed x 1; fettered adds Force x 3 |
| 15 | Complex forms | (known - free) x 4, never negative |
| 16 | AI programs | over the free number, 5 normal / 8 advanced; unused advanced slots may hold normal programs |
| 17 | Initiation / submersion | 2.5 |
| 18 | Critter powers | each power's own karma |

Never charged: native languages, power use by adepts, traditions, gear other than bonded foci.

### 2.1 Contacts
- Points for one contact = Connection + Loyalty, +1 family, +2 blackmail, + `ContactKarmaDiscount`
  effects, with a floor of 2 + `ContactKarmaMinimum`. A free contact is 0 (`Contact.cs:1039-1063`).
- Cost = max(0, points used - free pool). Group contacts and enemies are outside the pool.
- Friends in High Places: contacts of Connection 8+ use a second pool of Charisma x 4. The excess of
  each pool is charged separately (CC:15101-15112, CH:22936-22965).
- Non-free group contacts are charged as positive qualities (points x `karmacontact`), and so use
  up the positive quality limit.
- **Quirk:** `karmacontact` is applied to group contacts but not to the ordinary overflow.

### 2.2 Qualities
A quality has a karma value, a "costs karma" flag, a "counts to the limit" flag and a source.

| Case | Costs karma | Counts to limit |
|---|---|---|
| Chosen by the player | yes | yes, unless `contributetolimit` is False |
| From metatype | no | no |
| From the priority talent row | no | no |
| Built-in metatype quality bought off | yes | no |
| Metagenic, character has a metagenic limit | no | no (own limit) |
| Magician, Adept, Technomancer etc. bought in a karma build | yes (15 to 35) | no |
| SURGE class quality itself | yes (e.g. 30) | no |
| Mentor Spirit with The Beast's Way or The Spiritual Way | no | no |
| Named by a `FreeQuality` effect | no | no |
| Added by another quality or module (`addqualities`) | no, unless `contributetobp="True"` | no, unless `contributetobp="True"` |

(QU:1800-1836, 2001-2036.) Repeated levels each cost the full value.

**Positive cost** (CH:54763-54837) = limit-counting positives + group contacts - the
`FreePositiveQualities` total; plus the part over the limit once more if doubling is on; plus
positives outside the limit. There is no floor at 0, so an unused allowance returns karma.

**Negative gain** (CH:54900-54998) = limit-counting negatives + enemy karma, adjusted by
`FreeNegativeQualities`; capped at the limit when "no bonus" is on; plus negatives outside the
limit. `FreeNegativeQualities` is written as a **negative** number in data (-5 means "5 points of
negative qualities give no karma"). It reduces the gain and can turn it into a cost.

**Mastery qualities** (`canbuywithspellpoints`): each free spell pays 5 karma of their cost. Spells
converted = min(free spells, mastery karma / 5 rounded down), and those spells leave the free pool.

**Metagenic**: positives and negatives each have their own limit (30 for SURGE class III), must
balance, and cost nothing. Positive may exceed negative by 1, which then costs 1 karma
(CC:15231-15235).

### 2.3 Spells and mystic adepts
- Only grade-0 spells not marked as a free bonus are counted, as spells, rituals and preparations.
- One shared free pool = talent `spells` + `SpellLimit` / `FreeSpells` effects + effects tied to an
  attribute ("half" rounds up) or to a skill's rating. A `touchonly` allowance is separate and only
  pays for touch spells.
- The pool is used up by spells, then rituals, then preparations. The rest cost 5 each, changed by
  `NewSpellKarmaCost` effects and never below 0.
- Mystic adept power points cost 5 each. With `priorityspellsasadeptpowers` they first use free
  spells one for one. They are saved as `magsplitadept`.
- An ordinary adept gets power points equal to Magic at no cost. A mystic adept gets only what is
  bought. `AdeptPowerPoints` effects add to both (CH:25770-25783).
- Spells and power points are only charged when the character is a magician or adept, or has some
  free-spell effect (CC:15358).

### 2.4 Foci
- A bonded focus costs Force x multiplier + adjustments. Individualisation is -2 (complete) or
  -1 (partial); `FocusBindingKarmaCost` and `FocusBindingKarmaMultiplier` effects apply too
  (`Focus.cs:285-425`).
- A bonded stacked focus costs the sum of its parts. **Quirk:** the individualisation discount
  never applies inside a stack (`StackedFocus.cs:395`).

### 2.5 Initiation (only with `allowinitiationincreatemode`)
- Grade g = (10 + 3g) x (1 - total discounts), rounded (`InitiationGrade.cs:383-408`).
- The first metamagic or echo of a grade is included; further ones cost 15. We also let an art bring one of its
  metamagics, rituals or enchantments along (Street Grimoire p. 139), which Chummer doesn't.
- Enhancements cost 2 each. **Quirk:** this is fixed, not read from `karmaenhancement`.
- Joining a group costs 5 once.

## 3. Points and karma on the same trait
Saved fields, all inside the `.chum5` root:

| Trait | Fields | Meaning |
|---|---|---|
| Attribute | `metatypemin`, `metatypemax`, `metatypeaugmax`, `base`, `karma`, `totalvalue` | `base` = points above the minimum; `karma` = levels bought above that |
| Active skill | `suid`, `base`, `karma`, `buywithkarma`, `specs/spec/free` | own levels only; free and group levels are not included |
| Skill group | `name`, `base`, `karma` | own levels only |
| Knowledge skill | the same plus `name`, `type`, native-language flag | |
| Character | `buildkarma`, `buildmethod`, `sumtoten`, `metatypebp`, `nuyenbp`, `startingnuyen`, `totalattributes`, `totalspecial`, `contactpoints`, `spelllimit`, `cfplimit`, `magsplitadept`, five priority fields, `prioritytalent` | |

- Free levels are not in these fields. They are `SkillBase`, `SkillLevel`, `SkillGroupBase`,
  `SkillGroupLevel` and `Attributelevel` entries under `improvements`.
- Attribute files that also carry a `value` field are older: there `base` includes the metatype
  minimum. Subtract it, and treat the rest of `value` as karma (AT:163-178).
- The samples save priority-talent qualities (Magician, Adept) with the source `Metatype`. Accept
  `Heritage` too; both are exempt.
- `priorityskills` appears twice, once as the row letter and once as the list of talent skills.
- `karma` at the root is **not maintained during creation** in this version: only the move to
  career assigns it (CC:23732). Recompute the balance on import.

### 3.1 Attributes
- Points come first, karma sits on top. With B = minimum + free levels + `base` and K karma levels:
  **cost = 5 x K x (2B + K + 1) / 2** (each level costs 5 x the new rating) (AT:3207-3295).
- Free levels (`Attributelevel`) are capped at metatype maximum - minimum. Any excess is lost and
  not refunded (AT:816-841).
- Special attributes use the same formula. Priority Magic is a raised **minimum**, not points.
- **Essence loss during creation lowers both minimum and maximum of Magic and Resonance**, and the
  karma cost uses the lowered figure. Resonance 3 with 5 points lost has B = 0, so one karma level
  costs 5, not 20. Three samples confirm it. The minimum stops at 0.
  - This holds with both Essence settings off (CH:46787-46835).
  - `esslossreducesmaximumonly`: the minimum only drops where it would exceed the lowered maximum.
  - `specialkarmacostbasedonshownvalue`: the loss is a penalty on the shown value instead, and
    minimum and maximum stay, so karma is priced on the unreduced rating (CH:46309-46323).
- `reverseattributepriorityorder`: karma is priced as if bought before the points.
- `alternatemetatypeattributekarma`: karma is priced as if the metatype minimum were 1.
- Raising one side past the maximum lowers the levels already bought to fit (AT:638-684, 2983-3027).
- At maximum: only the eight physical and mental attributes are counted (at their natural maximum,
  however reached) against `maxnumbermaxattributescreate`. Special attributes are exempt.
- **Quirk:** the live ledger reads the effects that change *point* cost where it should read the
  ones that change *karma* cost, so attribute karma discounts have no effect in creation
  (AT:3281-3295).

### 3.2 Active skills
Rating = point side + karma side, each capped at the rating maximum.

- Point side = own `base` + free `SkillBase`. If the group has a point rating, the group's rating
  replaces the own `base` (free `SkillBase` levels still add). With `usepointsonbrokengroups` on and
  strict mode off, own points add on top of the group's as well (SK:1764-1779).
- Karma side = own `karma` + free `SkillLevel` + the group's karma side.
- **Talent-row skills are free on the point side; life module skills are free on the karma side.**
- Points spent = own `base` + 1 per non-free specialisation not bought with karma, then cost effects
  (SK:4109-4159). Own points can only be entered in priority methods.
- Karma cost of going from L to U = 2 x (U(U+1) - L(L+1)) / 2, where L is everything other than own
  karma. The first level from 0 uses the "new skill" price (SK:4170-4243, 8932-9031). Free karma
  levels sit below bought ones, so they make the bought ones dearer.
- When the group also has karma levels, own levels are charged for the stretches the group did not
  pay for.
- Point overflow: knowledge ranks beyond the free pool are paid from active skill points in the
  priority methods (SS:3821-3834).

### 3.3 Specialisations
- 1 skill point, or 7 karma when "bought with karma" is set on the skill.
- Active skills in karma methods always pay 7 karma. Knowledge skills follow only the flag.
- The flag is forced on when the skill has karma levels but no points and no free points (unless
  `allowpointbuyspecializationsonkarmaskills`), and when specialisations break groups and its group
  is rated (SK:9755-9783). It is forced off at rating 0.
- Specialisations marked free cost nothing. Exotic skills never pay for one.
- At most one specialisation per active skill at creation.

### 3.4 Skill groups
- Group rating = group points + `SkillGroupBase`, plus group karma + `SkillGroupLevel`.
- Group points replace the members' own points: entering them zeroes the members' `base`.
- Karma cost = 5 x (U(U+1) - L(L+1)) / 2, where U is the **lowest** member rating and L = U minus the
  group's own karma levels (SG:3294-3379).
- Group points are blocked if any member has own or free points. Group karma is allowed while every
  member totals at least the highest member's point side.
- Strict mode (`breakskillgroupsincreatemode` True): any own rating on a member blocks the group;
  group karma clears members' karma and specialisations.

### 3.5 Knowledge and languages
- Karma cost 1 x the same triangle; specialisations 7 karma if the flag is set (KS:1024-1130).
- Points = `base` + specialisations, after category effects such as 50% for College Education
  (KS:1304-1354).
- Points can be entered in any build method while the free pool is above 0.
- Native language: no rating, no specialisation, no cost. Limit 1 + `NativeLanguageLimit`.

## 4. Magic, Resonance and the talent row

### 4.1 Priority methods
- The row sets the attribute's **minimum** (`magic`, `resonance`, `depth`). The maximum is the
  metatype's, or the row's value if higher. Special points raise it from there (MP:1926-1964).
- The row's qualities are added free and outside the limit. They are what switch the attribute on.
- `spells` and `cfp` set the free spell and complex form pools. No other code sets them.
- `skillqty` skills each get `skillval` free point levels; `skillgroupqty` groups get
  `skillgroupval`. They are chosen in the dialog, up to 3, no repeats except exotic skills
  (MP:1977-1996, 2387-2481).

| Row | Magic / Resonance | Spells or forms | Free picks at rating |
|---|---|---|---|
| A Magician, Mystic Adept | 6 | 10 | 2 magical skills at 5 |
| A Technomancer | 6 | 7 | 3 resonance skills at 5 |
| A / B / C / D / E A.I. | 6 / 4 / 3 / 2 / 1 | - | 2 matrix at 5 / 2 at 4 / 1 at 2 / - / - |
| B Magician, Mystic Adept | 4 | 7 | 2 magical at 4 |
| B Technomancer | 4 | 4 | 3 resonance at 4 |
| B Adept | 6 | - | 1 active skill at 4 |
| B Aspected / Apprentice | 5 | - | 1 group at 4 |
| C Magician, Mystic Adept | 3 | 5 | none |
| C Technomancer | 3 | 3 | 3 resonance at 2 |
| C Adept | 4 | - | 1 active skill at 2 |
| C Aspected / Apprentice | 3 | - | 1 group at 2 |
| C Enchanter | 5 | - | Enchanting group at 4 |
| C Explorer | 5 | - | 2 of Arcana, Assensing, Astral Combat at 6 |
| D Adept, Aspected, Apprentice | 2 | - | none (Aspected picks its group at 0) |
| D Aware | 3 | - | 1 specific skill at 4 |
| E Mundane | - | - | - |

Choice lists by `skilltype`: `magic`, `resonance`, `matrix` (skills of that kind), `specific`
(`skillchoices`), `grouped` (`skillgroupchoices`), `xpath` (a filter on `skills.xml`), none = any
active skill (MP:720-750). Adept's filter excludes Resonance and Depth skills and grouped magical
skills. Aspected: Conjuring, Enchanting or Sorcery. Apprentice: Conjuring or Sorcery. The Aspected
choice also fixes which group the quality unlocks. Talent rows may restrict metatype.

### 4.2 Karma methods
- Buy the quality at its listed karma: Magician 30, Mystic Adept 35, Adept 20, others 15. It does
  not count to the quality limit.
- The attribute then starts at the metatype minimum (normally 1, maximum 6) and is raised with karma.
- There are **no free spells or complex forms**: every one is charged.

## 5. Life modules
Data: `lifemodules.xml`, 165 modules; 26 of them offer versions (186 versions in all).

### 5.1 Stages

| Order | Stage | Karma |
|---|---|---|
| 1 | Nationality (8, all with versions) | 15 |
| 2 | Formative Years | 40 |
| 3 | Teen Years | 50 |
| 4 | Further Education | 40, 55, 65, 80 or 115; "Skipped Further Education" 0 |
| 5 | Real Life (69) | 100 |

- The picker opens at the first of stages 1 to 4 that has no module yet, otherwise at stage 5
  (CC:5966-5988). "Add another" repeats this.
- The order is only guidance. The user can switch the stage filter off and choose anything.
- **No stage is required or limited by the program.** A LifeModule character with no modules, or with
  two nationalities, passes validation. Any module may be repeated.
- `required` (metatype or quality) hides a module only while the filter is on. In data it is used
  for the four magical educations, ork/troll modules, and two Tir Tairngire versions.
- A version inherits every field it lacks from its module. Bonuses of both are combined
  (QU:2709-2746). Pick a version when the module has them.
- **Quirk:** as written, the picker's OK button is enabled only for nodes that have children, which
  would make leaf modules and versions unselectable (LM:216-256). Probably a UI defect; do not copy.
- Karma = the module's `karma` x `karmaquality`. It is not a positive quality and does not touch
  the quality limit. Leaving the LifeModule method deletes the modules.

### 5.2 Effects

| Tag | Missing `val` | Effect | Notes |
|---|---|---|---|
| `attributelevel` + `name` | 1 | free attribute levels | capped at the metatype range, overflow lost |
| `attributelevel` + `options` | 1 | player picks one listed attribute | |
| `skilllevel` + `name` | 1 | free levels on the karma side | `spec` children (28) are ignored: no specialisation is given |
| `skilllevel` + `options` (7) | - | **Quirk:** nothing happens, only a log entry | intended as a choice |
| `skillgrouplevel` + `name` | 1 | free group levels | the one with `options` does nothing |
| `knowledgeskilllevel` | 1 | adds `val` to the **general** free knowledge pool | name, group and options are ignored; no skill is created |
| `freenegativequalities` | - | reduces karma gained from negatives | negative number |
| `freepositivequalities` | - | reduces positive quality cost | |
| `addqualities` / `addquality` | - | adds the quality at 0 karma, outside the limit | `select` forces its text, `rating` repeats it; requirements still apply unless `forced`, and failing them aborts |
| `qualitylevel group="SINner"` | - | section 5.3 | |
| `pushtext` | - | supplies the text for the next quality that asks for one | last in, first out |
| `addskillspecialization` | - | adds the specialisation to an active skill | **Quirk:** not marked free, so it costs 7 karma in LifeModule builds |
| `nuyenamt` | - | adds to starting nuyen (15,000 to 32,000) | |
| `addcontact` | 1 / 1 | contact of Connection 4, Loyalty 3, free | |
| `selectquality` | - | player picks from the list | |
| `selectskill` | - | a **dice pool bonus**, not levels, for the chosen skill | intended as levels |

(IM: `attributelevel` 2257, `skilllevel` 2345, `pushtext` 2368, `knowledgeskilllevel` 2490,
`skillgrouplevel` 2515, `nuyenamt` 2580, `addqualities` 5718, `addskillspecialization` 5891.)

- `val` 0 occurs 23 times (15 of them on knowledge skills) and has no effect in practice; it seems
  to mean "gains the skill or specialisation but no level".
- Levels from several modules add up. Totals over the rating maximum are lost without refund
  or reassignment.
- Placeholders such as `[Any]` (77), `[City]` (30), `[Matrix-related]`, `[Language]`, `[Profession]`
  occur only in knowledge names and `spec`. As both are ignored, they are never resolved. A better
  tool would ask the player and create the skill.
- `story` text uses `$name` macros (`$real` = the character's name) from the `storybuilder` section.
  It has no rules effect.

### 5.3 SINner levels and the free-quality numbers
`qualitylevels.xml` defines the group SINner: 1 National, 2 Criminal, 3 Corporate Limited,
4 Corporate. The highest level among the modules wins (CH:55986-56356).

- **Quirk:** processing stops unless the character **already has** a quality named "SINner (...)". So
  the modules can upgrade or replace a SINner quality, but never give the first one.
- A quality placed this way costs or returns karma like a chosen one.
- `qualitylevel` written inside `addqualities` (11 modules, all level 2 or 3) is ignored.
- `freenegativequalities` is sized to cancel the qualities the module gives. Nationality carries -5
  for SINner (National); Street Urchin carries -22 for Paranoia 7 + Flashbacks 7 + Uneducated 8.
- **Quirk:** `addqualities` already makes those qualities worth 0, and no `addquality` in the data
  sets `contributetobp`. The allowance therefore cancels nothing and becomes a charge, while
  `freepositivequalities` becomes a refund. By this reading Street Urchin nets 40 + 22 - 9 = 53
  karma, and a nationality with -5 and no SINner quality nets 20. UNCONFIRMED at run time.
- Recommended: treat the module and its qualities as costing exactly the module's karma, and grant
  the SINner level outright.

### 5.4 What personafix does differently

`crates/data/src/life_modules.rs` reads the modules, `crates/core/src/rules/life_modules.rs` applies
them. Chummer has no sample characters for this, so it is tested on the data alone: every module
and version is read, and the qualities given agree with `freepositivequalities` and
`freenegativequalities` wherever those are set, apart from three entries listed in the test.

- A module costs its karma and nothing else. Its qualities are free and outside the limit.
- SINner is granted outright, at the highest level, unless the player chose one.
- Knowledge skills are created. What the player leaves open, and values over 6, become points for
  any knowledge skill, which is all Chummer gives.
- A language at 0 is a mother tongue.
- `skilllevel` and `skillgrouplevel` with `options`, and `selectskill`, give levels of the chosen
  skill. A `spec` gives that specialization for free.
- The same quality from two modules counts once. Levels over a maximum are lost, with a warning.

## 6. Moving to career mode

### 6.1 Blocking errors (CC:22280-23548)
A character set to ignore rules skips all of these.

| Area | Error |
|---|---|
| Karma | remaining below 0 (unless freestyle); staged-purchase drake qualities are added back first |
| Qualities | positive or negative over the limit, unless the "exceed" setting is on; metagenic over its limit or unbalanced |
| Points | attribute, special, skill group, active or knowledge points overspent |
| Attributes | too many at natural maximum |
| Skills | an active skill with more than one specialisation; too many native languages |
| Contacts | a contact above 7 points (Friends in High Places relaxes this for Connection 8+) |
| Martial arts | more than 1 art not from a quality; more than 5 techniques |
| Magic | no tradition or stream when one is needed; more power points used than owned |
| Nuyen | nuyen or stolen nuyen below 0 |
| Gear | availability over the limit (Restricted Gear exempts some); banned ware grades; capacity exceeded with `enforcecapacity`; illegal drone downgrades |
| Essence | below 0.01; Prototype Transhuman allowance exceeded |

Not checked: life module stages, sub-choices left open, unused karma-to-nuyen conversion.

### 6.2 Warnings (yes / no, "no" cancels)
- Fewer native languages than allowed. Asked even when there are errors.
- If otherwise valid: unspent attribute, special, skill, group, knowledge or contact points, free
  spells or complex forms.
- Karma above `karmacarryover`, or nuyen above `nuyencarryover`: the excess will be lost.

### 6.3 What carries over (CC:23700-23740)
- Karma = min(remaining, `karmacarryover`), in every build method. The karma-method warning is worded
  as if nothing carries over; that is not what happens.
- Nuyen = min(remaining, `nuyencarryover`) + the lifestyle starting-cash roll (not below 0).
- A character with no lifestyle is given Street. A backup save is offered.

## 7. Verification
27 samples in `Chummer.Tests/TestFiles` have `created` False: 2 Priority and 25 SumtoTen. The ledger
above was run over all of them and compared with the saved root `karma`.

**Result: 26 match (one of them only after converting an old save layout), 1 does not.** Assumptions behind that number:
- The samples all name a `default.xml` settings file that is not among the test files; its contents
  are unknown.
- Every saved figure is 5 or less, so the samples cannot tell "karma remaining" from "remaining,
  capped at the carryover of 7".
- Several have more negative karma than the limit and only balance with
  `exceednegativequalitiesnobonus` **on**. This was inferred from the numbers. The Standard preset has
  it off, so they would fail validation there.
- Davis Jones (5.183) matches only after converting the old attribute layout (section 3). That was
  worked by hand: Reaction costs 10, not 15, which turns -5 into 0.
- Saved attribute points equal the row in every file, except the same old file before conversion.
- Not checked: nuyen totals, focus types other than those present, initiation, AI, spirits.

### 7.1 Miko (Priority, worked by hand)
Elf D, attributes B, talent A Magician, skills C, resources E, budget 25.

| Pool | Working | Result |
|---|---|---|
| Attributes | 1+2+2+1+4+3+2+5 | 20 of 20 |
| Special | none | 0 of 0 |
| Skill groups | Stealth 2 | 2 of 2 |
| Active skills | ratings 25 + 3 specialisations | 28 of 28 |
| Contacts | 3 contacts of 7; Charisma 7 x 3 | 21 of 21 |
| Spells | 10 known | 10 of 10 |
| Knowledge | ratings 13 + 2 specialisations; (4 + 3) x 2 | **15 of 14** |

| Karma | Change | Balance |
|---|---|---|
| Budget | | 25 |
| SURGE III 30, Mentor Spirit 5 | -35 | -10 |
| Phobia 8, Poor Self Control 5, Lightweight 6, One Born Every Minute 5 | +24 | 14 |
| Metagenic 19 against 19 | 0 | 14 |
| Perception 1 to 2 | -4 | 10 |
| Nuyen | -10 | **0**, saved 0 |

The knowledge pool is one over, and with 28 active points already used the overflow rule cannot
absorb it. **Unexplained.** The free Counterspelling and Spellcasting levels (5 each) are in
`improvements`, not in the skills' own `base`.

### 7.2 Harmony (SumtoTen, Mystic Adept A)
25 - 10 positive + 25 negative (30 held, capped) - 10 nuyen - 30 for six power points = 0, saved 0.
Pacifist Adept is a mastery quality: one free spell pays its 5 karma, which leaves 9 free for 10
known, so one spell costs 5. The two cancel, so this file does not test the conversion; `resub`
does. It has 10 free spells, 8 known and a 10-karma mastery quality:
25 - 25 + 25 - 5 nuyen + 10 converted - 30 power points = 0, saved 0.

### 7.3 Gangerbean (SumtoTen, Adept D, Essence 4.00)
25 - 25 positive + 25 negative (26 held, capped) - 10 for Logic 1 to 2 - 5 for Magic - 8 for a Force 4
qi focus = 2, saved 2. Magic 2 is lowered to 0 by Essence loss, so its karma level costs 5 rather
than 15.

### 7.4 Points that did not match
- **Ocelot2.0**: calculated 0, saved 1. Its metagenic qualities are 28 against 27, so the 1-karma
  balance charge applies; the saved figure is what results without it. Unexplained.
- **Knowledge overflow into active points** is confirmed by BLUE (44 + 2 of 46), Ghile Mear (17 + 1
  of 18) and Spirit_Warden (35 + 1 of 36). Miko contradicts it, as above.
- Fuzzy-chargen, Munin, Soma and Mittens have half-price knowledge categories; their knowledge
  pools were not verified.
