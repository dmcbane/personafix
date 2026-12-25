# SR5 `<bonus>` effects: behaviour specification

Behaviour of Chummer5a's bonus tags, described independently for a clean reimplementation.
"Record X" means: create an *improvement* entry of type X (source, source id, improved name,
value, rating, augmented, min, max, augmented max, unique key, condition, exclude, target).
Totals are computed from the enabled entries. `UNCONFIRMED` = not verified in the source.

## 1. Shared mechanics
### Value expressions
Numeric payloads are evaluated when the bonus is applied, in this order:
1. `FixedValues(a,b,c)` picks the item at position Rating (1-based; rating <= 1 gives the first,
   past the end gives the last; nesting and embedding in a larger expression are allowed).
2. `Rating` and `{Rating}` are replaced by the item's rating.
3. Attribute placeholders: `{STR}` (total), `{STRUnaug}` (natural value), `{STRBase}`,
   `{STRMinimum}`, `{STRMaximum}`, same for the other attributes.
4. The result is evaluated as an XPath arithmetic expression (`div`, `floor()` etc.).
   Failure or empty input gives 0.

Integer targets round the final total, not each entry. Rating is not multiplied in implicitly;
exception: attribute-type entries also carry a rating multiplier, which these tags leave at 1.

### Stacking (`unique`, `precedence`, `group`)
Every entry may carry a unique key. It comes from the `<bonus unique="...">` attribute (applies to
all child tags), replaced on some tags by `precedence` (key `precedenceN`) or `group`.

Totals are computed per (type, improved name), then summed over names. For non-custom entries,
let N = sum of entries with no key:
- Any `precedence0` present: max(N, highest `precedence0` + all `precedence-1`). All other keyed
  entries are ignored.
- Else any `precedence1` present: max(N, sum of `precedence1` + sum of `precedence-1`).
- Else: N + the highest value within each distinct key.

User-made custom entries are computed separately (highest per key + unkeyed, no precedence rules)
and always added.

**Exception: skill pools ignore keys entirely.** They are a plain sum of matching entries.

Armor-type tags: `group` overrides `precedence` (key `group<name>`).

Tags that honour `precedence`: `specificattribute` (on the tag or on `name`), armor family,
`dodge`, `initiativedice`/`initiativepass`, `skillwire`, `skillsoftaccess`, `specificskill` (no
effect on pools, see above), `skillattribute`, `skilllinkedattribute`, `addlimb`, and
`conditionmonitor` threshold children. `initiative` and `matrixinitiativedice` ignore it even when
the data carries it.

Drug boost: `drugpositiveattributemodifier` adds its value once to each counted positive
drug-sourced attribute entry whose drug category matches `@category`.

### Enable / disable and conditions
- Entries have an enabled flag; disabled ones are ignored. Unequipping an item (or removing a
  modular limb) disables its entries; equipping re-enables them. Foci only apply when bonded.
  Cyberware mounted in a vehicle gives the character nothing wireless.
- `wirelessbonus` applies while the item has wireless on, is equipped, and its parent is not
  wireless-off. It is recorded under a separate source id. With `@mode="replace"` the normal bonus is
  removed while wireless is on and restored when off; otherwise both apply.
- Cyberware `pairbonus` applies to every second matching item (same selection; left/right
  location matching when the pair list only names itself). `wirelesspairbonus` likewise.
- Condition: entries with a non-empty condition are excluded from normal totals. Exceptions:
  `career` or `/character/created` count after creation; `create` or `/character/created = false`
  count during creation.
- Situational evaluation (dice rolls) understands `and`/`or`/`not(...)`/parentheses; on a skill or
  skill group a bare condition matches a specialization name. `LimitCondition_*` values are display
  keys for situational modifiers.

### Player selections
Three pieces of state are passed from one sibling tag to the next within one bonus:
*forced value* (preset by the parent data, e.g. a quality added with `select`), *limit selection*,
and *selected value* (the answer; stored on the item and shown as its "extra").
- `selecttext` is resolved before all other siblings. Source order: forced value, a queued
  `pushtext` string, an existing limit selection, else prompt. Without `@xml`/`@xpath` it is free
  text; with them it is a list from that data file (`@allowedit` permits typing). It records `Text`.
- Other `select*` tags use a forced value to skip or restrict the prompt, then write the selected
  value. Lists with exactly one entry are auto-picked (attribute pickers).
- Later siblings reuse it: e.g. `spellcategorydrain` with no `category` applies to the selected
  value. Multiple spirit picks append to the selected value, comma separated.
- Cancelling any selection rolls back the whole bonus.

### Unknown tags
A tag with no handler that has any content (text counts) fails the bonus and rolls back all of it.
An empty unknown tag is skipped. This affects `uneducated` (empty: silently nothing),
`defensetest` and `astralreputation` (text content: the bonus fails as written).

### Attribute pickers (shared by `select*` attribute tags)
Candidates: listed `attribute` children, else all; minus `excludeattribute`; never ESS; MAG, RES,
DEP only if enabled; MAGAdept only for mystic adepts using a second MAG.

### Skill pickers (`selectskill` and nested forms)
Filters: `@knowledgeskills`/`@knowledgeskill`, `@skillcategory` and `@excludecategory` (comma
lists), `@limittoskill`, `@limittoattribute`, `@minimumrating`, `@maximumrating`, `@select`
(preset), `@prompt`.

## 2. Tag families
"val" = the evaluated text or `val`/`value` child. Count is occurrences in the data.

### Attributes and essence
| tag (count) | payload | effect | notes |
|---|---|---|---|
| enableattribute (542) | name (MAG/RES/DEP) | unlocks the attribute | `min`/`max`/`aug`/`val` in data are ignored by this tag |
| attributelevel (412) | name or options; val (plain number, default 1) | free attribute levels | total capped at metatype max - min; `options` = player picks |
| specificattribute (126) | name, val, min, max, aug, affectbase, condition, precedence | val = augmented bonus; min/max/aug raise the metatype min/max/augmented max | `max` of form `N-natural` means N minus metatype max; `affectbase` targets the natural value |
| attribute (77) | name, value | drug form; converted to `specificattribute` | |
| selectattributes (24) | selectattribute[]: attribute/excludeattribute, val, min, max, aug, affectbase | one pick per child, same effect as `specificattribute` | numbers are plain integers only, no expressions; picks summarised as "BOD (2)" |
| selectattribute (4) | attribute/excludeattribute, val, min, max, aug, affectbase | pick one, same effect | expressions allowed; no `val` = only records the choice |
| replaceattributes (23) | replaceattribute[]: name, min, max, aug | replaces metatype min / max / augmented max | zero fields do not replace; last enabled entry wins; ignored for shapeshifters |
| cyberseeker (4) | attribute or `BOX` | per 2 cyberlimbs (max 2 steps): +1 augmented to that attribute; `BOX`: -3 physical boxes per step | recalculated as limbs change |
| addlimb (3) | limbslot, val, precedence | raises limb count (total and per slot) used for cyberlimb averaging | |
| essencepenalty (12) | val | added to essence (negative lowers) | |
| essencepenaltyt100 (23) | val | as above, val/100 | |
| essencepenaltymagonlyt100 (22) | val | val/100 applies to the MAG-specific essence only | does not change shown essence |
| essencemax (1) | val | added to essence maximum | |
| drugpositiveattributemodifier (2) | text=val, @category | boosts positive drug attribute bonuses (section 1) | |
| attributekarmacost (1) | name, val, min, max, condition | karma delta for a raise whose new rating is in [min, max] | max 0 = open; cost = base x multipliers + deltas, at least 1 unless base option is 0 |
| specialattburnmultiplier (1) | val (percent) | scales how much essence loss burns MAG/RES | each entry adds (val/100 - 1) to the multiplier |

### Skills
| tag (count) | payload | effect | notes |
|---|---|---|---|
| specificskill (317) | name, bonus, max, condition, applytorating, disablespecializationeffects, misceffect | `bonus` = pool modifier; `max` raises rating cap | `applytorating` moves bonus into the rating; `misceffect` is a note |
| skillcategory (68) | name, bonus, exclude, condition, applytorating | pool modifier for all skills in category | |
| skillgroup (29) | name, bonus, exclude, condition, applytorating | pool modifier for skills in group | `exclude` matches skill or category |
| selectskill (34) | picker filters; val, max, applytorating, disablespecializationeffects, disableupgrades | pick a skill; `val` = pool (or rating) modifier, `max` raises cap | creates a missing knowledge or exotic skill; the `disableupgrades` value is used as "allow upgrades" for a new knowledge skill (despite its name: `False` locks, `True`/absent allows) |
| skillattribute (9) | name (attribute), bonus, exclude, condition | pool modifier when a roll uses that attribute | |
| skilllinkedattribute (4) | name (attribute), bonus, exclude, condition | pool modifier for skills linked to that attribute | |
| swapskillattribute (1) | attribute, limittoskill (+ skill filters) | alternate roll of that skill with another attribute | recorded name = attribute, target = skill |
| swapskillspecattribute (1) | attribute, limittoskill, spec | same, only for that specialization | |
| skilllevel (1239) | name or selectskill; val (default 1) | free skill levels | plain number |
| skillgrouplevel (152) | name or selectskillgroup; val (default 1) | free group levels | plain number |
| knowledgeskilllevel (517) | name, group, val, selectskill | with `selectskill`: free levels on the chosen knowledge skill; otherwise only free knowledge points (val) | `name`/`group` are ignored |
| knowledgeskillpoints (1) | val | free knowledge skill points | |
| unlockskills (28) | comma list text, @name | pick a skill filter (e.g. Magician) and add those skills; `@name` narrows to one skill | a queued `pushtext` preselects |
| skilldisable (28) | skill | skill unusable (pool 0) | |
| skillgroupdisable (40) | group | group and its skills unavailable | |
| skillgroupdisablechoice (1) | optional group list | pick a group to disable | |
| skillgroupcategorydisable (1) | category | groups of that category unavailable | |
| blockskillcategorydefaulting (4) | category | no defaulting in category | |
| allowskilldefaulting (1) | skill or empty | permits defaulting even on non-default skills; empty = all | blocks still win |
| reflexrecorderoptimization (1) | empty | a Reflex Recorder (matched to the skill or any skill in its group) removes the default penalty | without this entry that check never runs; the Recorder has no penalty effect here |
| hardwires (2) | text=rating, skill picker attrs | pick a skill; its rating is at least fixed to this | overrides skillsoft rating |
| skillwire (3) | text, precedence | max activesoft rating supported | |
| skillsoftaccess (2) | text, precedence | max rating of softs accessible; enables knowsofts | |
| activesoft (1) | val + picker | chosen active skill gets a soft rating val | |
| skillsoft (2) | val + picker | adds chosen knowledge skill at rating val | |
| addskillspecialization (5) | skill, spec | grants a free specialization | skipped if the skill is absent |
| addskillspecializationoption (45) | skill or skills/skill, spec | adds `spec` to the offered list | martial-art source + setting: also granted free |
| selectexpertise (1) | picker, @limittospecialization | pick skill and spec; grants an expertise | |
| nativelanguagelimit (1) | val | allowed native languages = 1 + val | |
| activeskillkarmacost (2), knowledgeskillkarmacost (5), skillcategorykarmacost (5) | name (empty = all), val, min, max, condition | val x number of rating steps of the purchase falling in [min, max] | applies only if min <= starting rating; cost = base x multipliers + deltas |
| knowledgeskillkarmacostmin (1) | val, min, max, condition | adjusts the minimum karma cost | |
| skillcategorykarmacostmultiplier (5), skillcategoryspecializationkarmacostmultiplier (4), skillgroupcategorykarmacostmultiplier (1) | name, val (percent), condition | multiply karma cost (skills / specializations / groups of category) | |
| skillcategorypointcostmultiplier (5) | name, val (percent), min | multiply skill point cost | applies when min <= points bought; point deltas use val x (min(points, max) - min) |

### Combat and weapons
| tag (count) | payload | effect | notes |
|---|---|---|---|
| reach (120) | text, @name | melee reach modifier | name restricts to that weapon |
| unarmeddv (9) | val | unarmed damage value bonus | |
| unarmeddvphysical (10) | empty | unarmed damage becomes Physical | |
| unarmedap (1) | val | unarmed AP modifier | |
| unarmedreach (2) | val | unarmed reach | |
| weaponskillaccuracy (15) | name or selectskill, value | accuracy for weapons of that skill (or weapon name) | |
| weaponaccuracy (1) | name (`[contains]X` = substring), value | accuracy for matching weapons | |
| weaponcategorydv (2), weaponcategorydice (1) | selectskill or selectcategory{category[], value} or name; bonus | DV / dice for that category or skill | with `selectcategory` the amount is read from its `value` child, so a sibling `bonus` yields 0 (Critical Strike data) |
| weaponspecificdice (3) | text, @type | pick one owned weapon (filtered by melee/ranged type); dice pool | |
| smartlink (4) | val | smartlink bonus to smartgun weapons | fixed unique key: highest only |
| throwstr (1) | val | STR bonus for thrown-weapon damage | |
| throwrangestr (1) | val | STR bonus for thrown range | |
| naturalweapon (318) | name, reach, damage, ap, accuracy, useskill, source, page | adds a free melee weapon | defaults: reach 0, accuracy Physical, damage `({STR})S`, ap 0 |
| addweapon (4) | name, fullcost | adds data weapon (cost 0 unless `fullcost`) | removed with source |
| damageresistance (15) | val | damage resistance pool | |
| dodge (6) | val, precedence | defense pool | |
| surprise (5) | val | surprise pool | |

### Armor
| tag (count) | payload | effect | notes |
|---|---|---|---|
| armor (68) | text, @group, @precedence | armor rating | group overrides precedence |
| firearmor (11), coldarmor (12), electricityarmor (4) | text, group, precedence | elemental armor, added on top of normal armor | |

### Initiative and movement
| tag (count) | payload | effect | notes |
|---|---|---|---|
| initiative (11) | val | flat initiative | `@precedence` ignored |
| initiativepass (260) | val, precedence | extra initiative dice | no precedence: key = `initiativepass`, highest only |
| initiativedice (6) | val, precedence | extra initiative dice | key = `initiativedice`; the two tags' winners add |
| matrixinitiative (1) | val | cold/hot sim matrix initiative (non-AI) | AI values ignore it |
| matrixinitiativedice (1) | val | cold/hot sim dice | fixed shared key: highest only; precedence ignored |
| matrixinitiativediceadd (1) | val | adds cold/hot sim dice | recorded as the same type as above (not the "Add" type), keyed by `unique` |
| walkmultiplier (35), runmultiplier (22) | category (Ground/Swim/Fly), val, percent | val adds to the multiplier; percent scales the result | zero skipped; no category = ignored |
| sprintbonus (8) | category, val, percent | val/100 metres per hit added; percent scales | |
| movementreplace (22) | category, speed (walk default/run/sprint), val | replaces base rate (highest replacement) | no category = all three |

### Condition monitors, resistances, tests
| tag (count) | payload | effect | notes |
|---|---|---|---|
| conditionmonitor (56) | physical, stun, threshold, thresholdoffset, sharedthresholdoffset, overflow | each child adds to its item (section 3) | threshold children accept `@precedence` |
| physicalcmrecovery (8), stuncmrecovery (8) | val | recovery pool | |
| addesstophysicalcmrecovery (1), addesstostuncmrecovery (1) | empty | add rounded essence to that recovery pool | |
| penaltyfreesustain (1) | text?, count, force | `count` sustained spells (up to `force`, unlimited if absent) cause no penalty | |
| toxincontactresist (24), toxiningestionresist (27), toxininhalationresist (18), toxininjectionresist (21) | val | BOD+WIL+val resist pool for that vector | |
| pathogencontactresist (22), pathogeningestionresist (13), pathogeninhalationresist (15), pathogeninjectionresist (13) | val | same for pathogens | |
| toxincontactimmune (4), toxininhalationimmune (6), pathogencontactimmune (4), pathogeninhalationimmune (6) | empty | pool shows Immune | |
| fatigueresist (25), radiationresist (2), sonicresist (1) | val | that resist pool | |
| physiologicaladdictionfirsttime (9), physiologicaladdictionalreadyaddicted (8), psychologicaladdictionfirsttime (7), psychologicaladdictionalreadyaddicted (6) | val | addiction test pool | |
| composure (2), memory (8), judgeintentions (4) | val | that attribute-only test | |
| judgeintentionsoffense (1), judgeintentionsdefense (3) | val | only the offensive / defensive variant | |
| spellresistance (5) | val | added to every spell defense / resistance pool | |
| mentalmanipulationresist (4), manaillusionresist (3) | val | pool LOG+WIL+val | |
| physicalmanipulationresist (1), physicalillusionresist (2) | val | BOD+STR+val; LOG+INT+val | |
| detectionspellresist (3), directmanaspellresist (1) | val | LOG+WIL+val; WIL+val | |
| decreasebodresist (1), decreaseagiresist (1), decreaserearesist (1), decreasestrresist (1), decreasecharesist (1), decreaseintresist (2), decreaselogresist (2), decreasewilresist (1) | val | that attribute + WIL + val (WIL counted twice for Decrease WIL) | |
| defensetest (1) | val | no handler: fails | |

### Magic
| tag (count) | payload | effect | notes |
|---|---|---|---|
| spellcategory (74) | name, val, condition | dice for spells of that category | condition such as `not(/spell/alchemical)`; its evaluation UNCONFIRMED |
| spelldicepool (8) | name or id, val | dice for one spell | |
| spellcategorydrain (3) | category (else selected), val | drain value modifier for category | |
| spellcategorydamage (2) | category, val | damage modifier | |
| spelldescriptordrain (1), spelldescriptordamage (1) | descriptor list, val | same by descriptor; `NOT(x)` excludes | |
| drainvalue (2) | text, @specific | drain value modifier (all spells or named) | |
| drainresist (3) | val | drain resistance pool | |
| newspellkarmacost (1) | text, @type, @condition | karma delta to learn spells | |
| freespells (2) | @attribute or @skill, @limit | free spell count = attribute total or skill rating; `half` halves round up, `touchonly` restricts to touch range | skill form also +1 per specialization matching a learned spell's category |
| addspell (1) | text=name, @alchemical/@extended/@limited/@barehandedadept | adds that spell free | |
| selectspell (2) | @category, @ignorerequirements | player picks a free spell | |
| allowspellcategory (1), limitspellcategory (9) | text, else pick (`@exclude`) | extend / restrict learnable categories | |
| allowspellrange (2) | range | permits that range | |
| blockspelldescriptor (1) | text or pick | forbids descriptor | |
| addspirit (20) | spirit[], @skill, @ratingdivisor, addtoselected | player adds summonable spirit types; with `@skill`, picks = skill rating / divisor | empty list = any |
| limitspiritcategory (11) | spirit[], addtoselected | restricts summonable spirits to a pick | |
| focusbindingkarmacost (56) | name, val, extracontains | binding karma delta for that focus (optionally with matching extra text) | |
| adeptpowerpoints (2) | val | adds power points | |
| specificpower (88) | name, val, bonusoverride, pointsperlevel | grants power with free levels (`pointsperlevel`: free points instead) | adept only, else nothing; `val` is a plain integer, absent = 0 levels; a power without levels always gets 1 |
| selectpowers (6) | selectpower[]: val, limit, ignorerating, pointsperlevel, @limittopowers | player picks power(s), free levels | adept only |
| selecttradition (132) | empty | pick a tradition; records `Tradition` | |
| addmetamagic (7) | text, @forced, @select | grants metamagic | unless forced, requirements must be met |
| metamagiclimit (2) | metamagic[] @grade | restricts metamagic choice per initiate grade | |
| quickeningmetamagic (1) | empty | enables quickening | |
| burnoutsway (1) | empty | Burnout's Way essence/power rules apply | exact math UNCONFIRMED |
| magicianswaydiscount (1) | empty | adept power cost discount (mystic adept way) | exact math UNCONFIRMED |

### Resonance, matrix, AI
| tag (count) | payload | effect | notes |
|---|---|---|---|
| livingpersona (13) | devicerating, programlimit, attack, sleaze, dataprocessing, firewall, matrixcm | appends each modifier expression to the Living Persona item's attributes | positive integers get a leading `+` |
| fadingvalue (40) | text, @specific | fading value modifier (all or named complex form) | |
| fadingresist (2) | val | fading resistance pool | |
| addecho (1) | name, @forced, @select | grants echo | requirements unless forced |
| actiondicepool (4) | name, @category, val | dice for a named matrix action (else pick) | |
| selectsprite (1) | empty | pick a sprite type; records `AddSprite` | |
| cyberadeptdaemon (1) | empty | Cyberadept: restores Resonance lost to essence on submersion | exact math UNCONFIRMED |
| allowspritefettering (1) | empty | permits sprite fettering | |
| selectinherentaiprogram (1) | empty | pick a free AI program | |

### Social, reputation, contacts, limits
| tag (count) | payload | effect | notes |
|---|---|---|---|
| limit (16) | name, value | drug form; converted to physical/mental/social limit | |
| limitmodifier (137) | limit, value, condition | adds a named limit modifier line | listed beside the limit, not summed into its base number |
| physicallimit (5), mentallimit (4), sociallimit (8) | val | adds to that limit | |
| selectlimit (1) | limit/excludelimit, val, min, max, aug, affectbase | pick a limit, bonus val | |
| notoriety (22) | val | notoriety | |
| publicawareness (4) | val | public awareness | |
| streetcredmultiplier (1) | val | street cred = career karma / (10 + val) | |
| astralreputation (1) | val | no handler: fails | |
| addcontact (5) | loyalty, connection, group, free, forcedloyalty, forcegroup, canwrite | creates a contact (read-only unless `canwrite`) | |
| selectcontact (2) | type (all/group/nongroup), forcedloyalty, free, forcegroup | pick existing contact, apply flags | fails if no contact |
| contactkarma (2) | val | contact karma delta | |
| contactkarmaminimum (1) | val | floor = 2 + val | |
| mademan (1), friendsinhighplaces (1), excon (1), fame (4), erased (1), overclocker (1) | empty | sets that character flag | Made Man also adds a contact; other downstream rules UNCONFIRMED |

### Money, lifestyle, availability, cost multipliers
| tag (count) | payload | effect | notes |
|---|---|---|---|
| nuyenamt (5) | text, @condition | added to starting nuyen | condition `Stolen` is tracked and excluded from the normal total |
| nuyenmaxbp (3) | val | raises karma-to-nuyen cap | |
| lifestylecost (156) | text, @lifestyle, @condition | percent modifier to lifestyle cost | entries from dependent qualities are summed, metatype/heritage entries summed, each group applied as one factor; all others multiply individually. `once` condition = one lifestyle only |
| trustfund (4) | level | records trust fund level | highest wins; lifestyle payment rules UNCONFIRMED |
| availability (1) | text, @id, @condition | availability modifier (all items or id) | |
| restrictedgear (1) | availability, amount | allows `amount` items up to that availability at creation | amount default 1 |
| blackmarketdiscount (1) | empty | pick a pipeline category; gear categories listing it in `@blackmarket` become discount-eligible | |
| dealerconnection (1) | category[] | pick a not-yet-taken vehicle category; vehicles of it are discount-eligible | key = choice; discount amount UNCONFIRMED |
| selectrestricted (1) | empty | pick an item for a fake license | only recorded as `Restricted`; no consumer found |
| cyberwareessmultiplier (2), biowareessmultiplier (5) | val (percent) | ware essence multiplier | entries add as offsets: 1 + sum(val/100 - 1) |
| cyberwaretotalessmultiplier (2) | val (percent) | second multiplier on total cyberware essence | entries multiply |
| genetechcostmultiplier (3), genetechessmultiplier (3) | val (percent) | genetech nuyen cost / essence multiplier | offsets add |
| prototypetranshuman (1) | val | adds to a bioware essence allowance | exemption rule UNCONFIRMED |
| adapsin (1) | empty | sets the Adapsin-enabled flag | essence math of Adapsin grades UNCONFIRMED |

### Grants and removes items, qualities, ware
| tag (count) | payload | effect | notes |
|---|---|---|---|
| addqualities (154) | addquality[] @select, @rating (copies), @contributetobp, @forced | adds qualities | free unless `contributetobp="True"`; skipped if requirements fail and not forced |
| selectquality (4) | quality[] (same attrs), discountqualities/quality @discount | player picks one; optional second discounted pick | discount is added to karma cost, min 1 |
| quality (13) | name, @rating | drug form: grants the quality while the drug is active | |
| qualitylevel (39) | text=level, @group | contributes levels to a quality group (e.g. SINner); the total selects the tier | tier selection details UNCONFIRMED |
| freequality (2) | quality id/name | that quality costs no karma | |
| disablequality (38) | quality id or name | that quality is disabled / cannot be taken | |
| freepositivequalities (11), freenegativequalities (44) | val | adjusts free quality karma allowance | |
| addgear (2) | category, name, rating, quantity, children/child, fullcost | adds gear (cost 0 unless `fullcost`) | first commlink becomes active |
| addware (2) | name, type, rating, grade | adds cyberware/bioware at cost 0; Essence Hole / Anti-Hole adjust the hole | requires `name`; the `id`-only Revitalization entry fails as written |
| martialart (1) | name | adds the martial art | |
| critterpowers (75) | power[] @rating, @select | adds critter powers | |
| optionalpowers (43) | @count, optionalpower[] @select | player picks count powers (min 1) | |
| critterpowerlevels (2) | power[]: name, val | raises a critter power's level | each entry counts 1 level regardless of `val` |
| limitcritterpowercategory (26) | category | restricts critter powers to category | |
| specialmodificationlimit (2) | val | allowed special modifications | |
| metageniclimit (3) | val | metagenic quality karma limit | |
| disablebioware (2) | empty | no bioware allowed | |
| disablebiowaregrade (17), disablecyberwaregrade (24) | grade name | grade unavailable | |

### Tabs and pure selections
| tag (count) | payload | effect | notes |
|---|---|---|---|
| enabletab (741) | name(s): magician, adept, technomancer, advanced programs, critter | enables that character feature | |
| selecttext (334) | @xml, @xpath, @allowedit | see section 1 | records `Text` |
| pushtext (24) | text, @group | queues a preset answer for a later `selecttext`/`unlockskills`; `@group` targets a quality group | last in, first out |
| selectweapon (3) | @includeunarmed, @excludecategory, @weapondetails (XPath filter) | pick owned weapon | records `Text` |
| selectarmor (1) | name prefix | pick an armor offering Custom Fit | records `Text` |
| selectcyberware (2) | category | pick a cyberware name | records `Text` |
| selectside (2) | empty | pick Left/Right | |
| selectmentorspirit (1) | empty | pick mentor; applies the mentor's own bonus and choices | |
| selectparagon (1) | empty | same for paragons | |
| ambidextrous (2) | empty | sets the ambidextrous flag | off-hand handling UNCONFIRMED |
| uneducated (1) | empty | no handler: nothing | |

### Vehicle mod bonuses
Read directly from installed, equipped, non-factory-included mods, not stored as improvements.
| tag (count) | payload | effect | notes |
|---|---|---|---|
| speed (9), offroadspeed (9), sensor (4), seats (4), pilot (2), accel (9), offroadaccel (9), handling (11), offroadhandling (6) | number or expression | a plain number (signed or not) is used in both steps: highest-of replace, then added. Expressions: without leading +/- replace only; with +/- add only | `Speed`, `Seats` etc. placeholders = current value. Wireless value supersedes for replacement and also adds |
| body (2) | expression | added to Body | |
| devicerating (1) | integer | added to vehicle device rating | |

## 3. Where totals are computed
"Bonus(X)" = stacked total of improvement type X (section 1).

**Attribute limits**
- Metatype min/max/augmented max, each replaced by `replaceattributes` when present.
- Minimum = metatype min + sum of entry `min`; floored at 0, then usually at 1 (0 allowed for
  EDG, MAG, RES, DEP, critters, or max 0).
- Maximum = metatype max + sum of entry `max` (ESS also + Bonus(EssenceMax)).
- Augmented maximum = metatype augmented max + sum of `max` + sum of `aug`. With an attribute
  clamp entry it equals Maximum.

**Attribute natural value**: min(max(base points + free levels + raw minimum + `affectbase`
augmented bonuses, minimum) + karma levels, maximum). Free levels are capped at max - min.

**Attribute total**
1. Natural value + min(augmented bonuses, augmented max - max + sum of `aug`).
2. Cyberlimbs (physical attributes, unless disabled): (sum of limb values x slots + meat value x
   missing limbs), divided by limb count, rounded up.
3. Cap at augmented maximum.
4. If below 1: result is 0 for EDG/RES/MAG, critters, max 0, non-AI DEP, when custom penalties are
   the cause, or armor encumbrance drives AGI/REA down; otherwise 1.
Cyberzombie MAG is fixed at 1.

**Skill pool**
1. Disabled skill: 0. Attribute total <= 0: 0.
2. Rating = max(cyberware rating, learned rating + `applytorating` bonuses). Learned = base +
   karma levels (free levels from `skilllevel`/group feed these). Cyberware rating = highest
   hardwire if any; else min(highest activesoft, min(Bonus(Skillwire), Bonus(SkillsoftAccess))).
3. Rating > 0: rating + attribute + modifiers + wound modifier + sustaining penalty.
4. Rating 0: if defaulting allowed, attribute + modifiers - 1 (0 if the penalty is removed) +
   wound + sustaining; else 0. Never below 0.
- Any entry with a non-empty condition, including `career`/`create`, is left out of the base pool.
- Modifiers = plain sum of non-`applytorating` entries for skill, group, category, attribute,
  linked attribute, and enhanced articulation (physical skills).
- Situational pool adds all unconditional entries plus only the single best matching conditional
  one (counting its specialization bonus).
- Rating cap = settings maximum (lower cap during creation) + sum of entry `max`.

**Armor**
1. General = Bonus(type), plus Bonus(Armor) for elemental types. Entries sourced from a worn armor
   or its mod count only for that armor piece.
2. No equipped armor: General.
3. Pieces written `+N`/`-N` are accessories: each adds to every base piece. A base piece named by
   the accessory's "Custom Fit (Stack)" receives the accessory's override value instead.
4. Accessory total per base piece is capped at STR (setting can uncap).
5. Result = highest base piece (own + accessories + General + its own entries). With accessories
   only: their sum capped at STR + General.
- Encumbrance: if the chosen piece's encumbering accessory total > STR + 1, AGI and REA take
  (STR - total) / 2 (negative).

**Damage resistance** = BOD + armor + Bonus(DamageResistance). Indirect spell soak uses the spell
resistance armor total instead of armor. Spell defense pools add Bonus(SpellResistance) (direct
physical soak starts from BOD), with no wound modifier.

**Initiative** = max(0, REA + INT + wound modifier + Bonus(Initiative)). Astral = 2 x INT + wound.
**Initiative dice** = min(setting minimum (1) + Bonus(InitiativeDice) + Bonus(InitiativeDiceAdd), max).
**Matrix**: AR = physical values (AI: INT + wound + home node Data Processing/Pilot). Cold and hot
sim = INT + commlink Data Processing + wound + Bonus(MatrixInitiative); AI uses its AR value.
Dice = sim minimum + Bonus(MatrixInitiativeDice), capped per sim type. AI dice = hot-sim minimum
+ Bonus(MatrixInitiativeDice) + Bonus(MatrixInitiativeDiceAdd), capped. Gear-sourced matrix entries are skipped while the
Living Persona is active.

**Condition monitors**
- Physical = 8 + ceil(BOD/2) + Bonus(PhysicalCM). AI: 8 + ceil(DEP/2) + bonus, or vehicle's.
- Stun = 8 + ceil(WIL/2) + Bonus(StunCM). AI: home node matrix monitor, no bonus.
- Overflow = BOD + Bonus(CMOverflow) + 1 (AI: 0).
- Threshold (boxes per -1) = 3 + Bonus(CMThreshold).
- Offset (boxes ignored): own = Bonus(CMThresholdOffset); shared = own + Bonus(CMSharedOffset) -
  max(other track filled - threshold - own, 0); use the larger. AI or the other track being
  penalty-free: own + shared, unreduced.
- Wound modifier = per track min(0, offset - filled) / threshold (truncated), summed; plus
  encumbrance if the setting is on. Penalty-ignore entries zero a track.

**Limits** (ceil of the division)
- Physical = (2 STR + BOD + REA) / 3 + Bonus(PhysicalLimit). AI: vehicle handling, else 0.
- Mental = (2 LOG + INT + WIL) / 3 + Bonus(MentalLimit). AI with home node: the base becomes the
  highest of itself, vehicle sensor, and node Data Processing.
- Social = (2 CHA + WIL + rounded essence) / 3 + Bonus(SocialLimit). AI with home node: 2 CHA is
  replaced by CHA + Data Processing (vehicle: higher of Data Processing and Pilot).
- Astral = max(Mental, Social).

**Other tests** (all + wound modifier + sustaining penalty unless noted)
Composure WIL+CHA; Judge Intentions INT+CHA (+offense bonus); Memory LOG+WIL; Lift STR+BOD;
Dodge REA+INT+Bonus(Dodge); Surprise REA+INT. Stun recovery BOD+WIL, physical recovery 2 BOD
(AI: Software pool), plus bonuses (no wound).

**Movement** per category: walk = (replacement or metatype base + val bonuses) x (1 + percent/100);
run likewise; sprint = base + val/100, x percent. Walk and run are multiplied by AGI (Swim:
(AGI+STR)/2).

**Essence** = base + Bonus(EssencePenalty) + Bonus(EssencePenaltyT100)/100 - installed ware cost.
Cyborg essence entry: fixed 0.1.

**Reputation**: street cred = karma / (10 + multiplier) + manual + bonuses (min 0); notoriety =
Bonus(Notoriety) - burnt street cred / 2 + manual; awareness = bonus, plus (cred + notoriety)/3
if the setting is on.

**Contact karma cost** = connection + loyalty (+1 family, +2 blackmail) + discount, at least
2 + minimum bonus.

## 4. Source line index
Paths are relative to `vendor/chummer5a/Chummer/Backend/`.
`ADD` = `Improvements/AddImprovementCollection.cs` (one handler per tag, named as the tag),
`IM` = `Static/Managers/ImprovementManager.cs`.

| topic | location |
|---|---|
| stacking / precedence / custom / drug modifier | IM:806-1508 |
| value vs augmented totals | IM:455, IM:601 |
| expression evaluation | IM:1603; Static/Extensions/StringExtensions.cs:7938, 8395; Attributes/AttributeSection.cs:2973 |
| selecttext, selection state, unknown tags, rollback | IM:2477-2985 |
| skill pickers | IM:1702-2340 |
| conditions | IM:1047, 7142, 7563 |
| attribute handlers | ADD:309, 336, 544, 882-1161, 2208, 2257 |
| skill handlers | ADD:664, 2345-2540, 2741, 2863-2942, 4478-4529, 5664, 5891-5960, 6353-6440 |
| selectexpertise, penaltyfreesustain | ADD:7089, 7137 |
| armor, dodge, initiative handlers | ADD:2962-3262 |
| conditionmonitor, livingpersona | ADD:2590, 2657 |
| weapon handlers | ADD:3492-3700, 6865-6905, 1912 |
| items and qualities | ADD:1770, 1864, 5549-5600, 5718-5886, 6775 |
| spirits, spells, costs | ADD:4923-5018, 5966-6241, 6303-6757 |
| movement handlers | ADD:3860-3940, 6250 |
| drug tag conversion | Equipment/DrugBonusCompiler.cs:362; Equipment/Drugs.cs:3097 |
| attributes | Attributes/Attribute.Core.cs:364, 458, 581, 816, 933, 1219, 1415-1577, 1588-1794, 1882-2032 |
| cyberseeker, redliner | Characters/Character.cs:45990-46080 |
| skill pool and rating | Skills/Skill.cs:2127, 2377, 2473, 2550, 2934, 3058, 4645, 5159, 7692 |
| armor total, encumbrance | Characters/Character.cs:33578, 37794 |
| damage resistance, dodge, tests | Characters/Character.cs:30332-30850, 33822, 34065 |
| initiative | Characters/Character.cs:29176, 29221, 29371, 29604, 29679, 29900, 29953, 30212 |
| condition monitors, wounds | Characters/Character.cs:38054, 38333, 38538, 38602, 38750, 49076 |
| limits | Characters/Character.cs:39531, 39599, 39738, 39940 |
| movement, essence, reputation | Characters/Character.cs:41240, 41479; 28027; 31736-32185 |
| free spells | Characters/Character.cs:49695 |
| lifestyle, ware multipliers | Equipment/Lifestyle.cs:4250-4385; Equipment/Cyberware.cs:9415-9530, 10442 |
| karma and point cost changes | Attributes/Attribute.Core.cs:3087; Skills/Skill.cs:4064, 8987 |
| spell defense pools | Characters/Character.cs:34286-37040 |
| contact cost | Characters/Contact.cs:1021 |
| wireless, pairs, equip | Equipment/Cyberware.cs:1430, 4677, 5101, 5235; Equipment/Gear.cs:5919, 6140 |
| vehicle mod bonuses | Equipment/Vehicle.cs:2085, 2545, 2646, 3300, 3403, 3853, 5800 |
