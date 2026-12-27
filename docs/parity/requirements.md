# `<required>` / `<forbidden>`: behaviour specification

How Chummer decides whether an item may be taken, described independently for a clean
reimplementation. Counts are element (or attribute) occurrences inside these blocks in our
catalogue. `UNCONFIRMED` = not verified. Source references are in the index at the end.

SR5 (Chummer5a) has one shared **checker** plus a separate **details filter**. SR4 (ChummerGenSR4)
has no shared code: each selection form has its own partial check. The SR6 fork's checker and filter
files are byte-identical to Chummer5a's.
**What personafix does** (`engine/may_take.rs`). One check decides for all kinds that are bought or
learned, in the lists, the shop and the ledger. It differs from Chummer on purpose:
- Every condition in the data counts, also those its forms never read (traditions, SR4 spells).
- Limits of ware count within one limb or the rest of the body. SR4 ware has none.
- Metamagics of the SR5 core rulebook need no art, as that book has none (p. 325-326).
- What a character has already, what something else brings and what drones get isn't refused.
- A house rule switches it off. Conditions that can't be told are shown as a note.

# SR5 (and SR6)
## 1. Structure
The checker returns "allowed" or "not allowed". In this order:

1. Ignore-rules option on: allowed (nothing below is looked at).
2. Flag limits (`chargenonly`, `careeronly`, `onlyprioritygiven`), then the copy limit (section 4).
3. `forbidden`: blocked if **any** child of **any** `oneof` in it tests true.
4. `required`: **every** `oneof` needs at least one true child, **and every** `allof` needs all
   children true. Several `oneof`/`allof` blocks are therefore ANDed.
5. Otherwise allowed. No block, or an empty `required`, restricts nothing.

| Point | Behaviour |
|---|---|
| Only the first `required` and first `forbidden` of an item are read | The data never repeats them |
| `forbidden` reads only `oneof` | `forbidden`/`allof` (1: Death Dealer quality) has **no effect** |
| `required` reads only `oneof` and `allof` | Direct `tradition` (4 spells), `skill` (1) and `spellcategory` (1, both on traditions) are **ignored** |
| `group` (54) | True when all its children are true; empty group is true |
| `grouponeof` (6) | True when any child is true; empty is false. `group` and `grouponeof` nest to any depth, inside `oneof`/`allof` or each other |
| Empty `oneof` in `required` | **Can never be met.** SR6 quality Impaired Attribute (Body) has one, so it cannot be taken |
| Empty `allof`, empty `oneof` in `forbidden` | No effect (SR6 has 31 empty `forbidden` `oneof`) |
| Unknown tag, or tag not usable in this context | False |
| `*details` inside `oneof`/`allof` | Only `weapondetails` works (needs a weapon parent; 1 use). Others there are false |
| `*details` directly under `required`/`forbidden` | Ignored by the checker; applied by the item's selection form (section 3) |
| `AND` `OR` `NONE` `NOT` | Exist only inside `*details` blocks (section 3) |

**Ignored item.** When swapping or re-checking a quality, its own name/id is ignored: it does not
count toward the limit and cannot satisfy or violate a `quality` test.
## 2. Tags tested by the checker
Unless noted: the element text is matched against the item **name (exact, case-sensitive) or source
id (case-insensitive)**, anywhere on the character, with no regard to disabled or suppressed state.
All thresholds are **inclusive** (>=) unless noted. A missing numeric child is read as 0.

### Identity and flags
| Tag (count) | True when |
|---|---|
| `quality` (2115), `characterquality` (4) | A quality with that name/id is on the character, from any source. `@extra` (1, value `Horse`): its chosen value must equal this exactly |
| `metatype` (126) | Text equals the metatype name or its id |
| `metatypecategory` (9) | Text equals the metatype category |
| `metavariant` (handled, not in SR5 data) | Name or id of the metavariant |
| `magenabled` (94), `resenabled` (33), `depenabled` (30) | MAG / RES / DEP is enabled; content ignored |
| `gameplayoption` (25) | Text equals the gameplay option name of the character's settings |
| `tradition` (38) | The character's current tradition or stream has that name/id |
| `traditionspiritform` (1) | The tradition's spirit form equals the text (a critter power id is resolved to its name) |
| `lifestyle` (4) | The base lifestyle of the parent lifestyle equals the text; with no parent, of any lifestyle |
| `lifestylequality` (22) | That lifestyle quality is on the parent lifestyle (no parent: any lifestyle). `@extra` as above |

### Owned items
| Tag (count) | True when / details |
|---|---|
| `cyberware` (240), `bioware` (69) | Installed ware **of that type**, at any nesting depth, excluding pieces that plug into a modular mount. Equipped state is not checked |
| `cyberwarecontains` (16) | Same, but the name **contains** the text (case-sensitive) |
| `critterpower` (12) | Owned critter power; always false if the critter tab is not enabled |
| `power` (36) | Owned adept power |
| `spell` (20) | Owned spell |
| `metamagic` (44) | Owned metamagic **or echo** (one list) |
| `echo` (handled, not in SR5 data) | Owned echo only |
| `martialart` (2) | Owned martial art |
| `martialtechnique` (4) | Technique under any owned martial art |
| `program` (16) | Owned AI program |
| `gear` (8) | **Top-level** gear only. `@minrating` (8): its rating >= this |
| `armormod` (1) | A mod on any armor. `@sameparent="True"` (1): only the parent armor's mods |
| `accessory` (116) | An accessory on the **parent weapon**; false without a weapon parent |
| `art` (36), `metamagicart` (57) | `art`: owned art. `metamagicart`: owned art, or owned metamagic of that name. If the "ignore art" setting is on, `art` is always true and `metamagicart` is true too (its veto looks for a tag the data never places that way) |

Handled by code but not in the data: `vehiclemod`, `weapon`, `biowarecontains`,
`cyberwarecategory`, `biowarecategory`, and the attributes `@rating` (exact), `@maxrating`,
`@minrating` (ware, mods, powers), `@count` (ware copies needed, default 1), `@select` (ware's
chosen value must equal), `@sameparent` (ware: direct children of the parent piece).

### Numbers
| Tag (count) | Rule |
|---|---|
| `attribute` (8) | Attribute `name` (MAG, BOD...) has `total` >= value. Uses the augmented total; with a `natural` child (2) the unaugmented value |
| `skill` (167) | See below |
| `ess` (12) | Positive text: Essence >= value. Leading `-`: Essence **strictly below** the absolute value (so `-5.0001` means "5 or less") |
| `ess` with `@grade` (9) | Instead of Essence, use the summed Essence cost of top-level ware (cyber and bio) whose grade name **contains** one of the comma-separated values. Same sign rule; `0.0001` means "has any such ware" |
| `initiategrade` (3), `submersiongrade` (1) | Grade >= text |
| `spellcategory` (6) | At least `count` owned spells whose category equals `name` |
| `spelldescriptor` (1) | At least `count` owned spells whose descriptor string contains `name` |
| `specialmodificationlimit` (7) | (special-modification accessories on all weapons, including vehicle, mount and underbarrel weapons) + text <= the character's special modification limit |

Also handled, unused in SR5 data: `attributetotal`, `careerkarma`, `damageresistance`, `skilltotal`,
`skillgrouptotal`, `streetcredvsnotoriety`, `nuyen`, `chargenonly`/`careeronly`/`onlyprioritygiven`
as children (behave as section 4).

`skill` children: `name` (which skill), `val` (minimum rating, default 0), `spec` (53 with `spec`
inside OR blocks; under `skill` it is a required specialisation), `type` (26; **presence** means
search knowledge skills, its text is irrelevant).
- Rating = bought points (base + karma) plus rating modifiers. No attribute, and skillsoft/wire
  ratings are not counted.
- `spec` must be an owned specialisation (or the exotic skill's specific), and fails if
  specialisation effects are disabled for that skill. Exotic skills may also be found as
  "Name (spec)". Skill groups are not consulted.
## 3. Details filters
`parentdetails` (70), `geardetails` (97), `weapondetails` (126), `vehicledetails` (99),
`weaponmountdetails` (12, special, see end). They test the **data-file entry** of the parent item
(parent gear/ware/armor, the weapon, the vehicle), not its current modified state. The ignore-rules
option does **not** bypass them. `forbidden` filter true hides the item; `required` filter false
hides it. `parentdetails` and `geardetails` both test the same parent.

**Logic nodes.** The block itself is AND.

| Node | Meaning |
|---|---|
| `OR` (227) | True if any child is true; empty is false |
| `AND` (22) | True if all are true; empty is true |
| `NOR`, `NAND` (unused) | Negations of the above |
| `NONE` (32) | True when there is **no parent item**; children ignored |
| `@NOT` (on `OR` 1, `attack` 1, `sleaze` 1, `attributearray` 2, `useskill` 10) | Negates that node's result (but see missing fields) |

**Field tests.** Any other element names a child field of the parent's entry. If the field occurs
several times, **any** match passes (`@checktype="all"` would demand all; unused). If both test and
field have child elements (`accessorymounts`/`mount`), recurse into them with AND (`@OR` makes it
OR).

| `@operation` | Comparison |
|---|---|
| absent, `==`, `equals`, unknown words | Text equal after trimming, case-sensitive |
| `!=`, `notequals`, `doesnotequal`, `<>` | Negated equality |
| `contains`, `like` | Substring, **case-insensitive** |
| `greaterthan`, `greaterthanequals` (and `>`, `>=`, variants) | Both sides must parse as integers, else false |
| `lessthan`, `lessthanequals` | Negation of >= / >. So non-integer text makes them **true** |
| `exists` | Field present (value ignored) |

- **Missing field:** false, even with `@NOT`. Exception: `exists` + `@NOT` is true.
- **Empty values:** if either side is blank, true only when both are blank and the operation is equality.
- **No parent item:** plain field tests are false, `@NOT` tests true, `NONE` true.
- Quirk: on a repeated field, less-than operations flip their sense on each further occurrence.

**Fields used** (counts from the catalogue): `name` (771, all uses including `skill`/`attribute`
children), `category` (335), `useskill` (26), `type` (33), `spec` (53), `spec2` (8), `ammo` (31),
`ammocategory` (5), `ammoforweapontype` (1), `weapontype` (3), `conceal` (21), `damage` (1),
`mode` (2), `id` (4), `accessorymounts` (2), `mount` (2), `body` (1), `seats` (1), `attack` (10),
`sleaze` (10), `dataprocessing` (8), `firewall` (8), `attributearray` (22). `@operation` occurs on
`name` (155), `category` (57), `ammo` (31), `attributearray` (22), `conceal` (21), `useskill` (10),
`attack` (9), `sleaze` (9), `dataprocessing` (8), `firewall` (8), `mode` (2), `body` (1),
`damage` (1), `seats` (1).

**`weaponmountdetails`** is not this filter. It lists allowed or banned option names in `control`
(20), `flexibility` (15) and `visibility` (15), matched exactly against the option's name (`None`
is a real value). When building the three dropdowns for the chosen size: a name listed in
`forbidden` is removed; if a `required` block exists, only names listed there for that category
remain (a category with no entry gets none). A second check on accept looks for these three tags
directly under `required`/`forbidden`, where the data never puts them, so it does nothing.
## 4. Limits and flags
| Item | Behaviour |
|---|---|
| `chargenonly` | Blocked once the character is in career mode (presence is enough) |
| `careeronly` | Blocked during creation |
| `onlyprioritygiven` | Blocked during creation with a priority-table build. Not blocked in career |
| `limit` | Maximum copies; blocked when owned >= limit. `False` = unlimited |
| Default `limit` | 1 for elements named quality, martialart, technique, cyberware, bioware (lifestylequality too, unless `allowmultiple`); all others unlimited |
| `limit` expressions | Arithmetic; `{arm}` `{leg}` `{skull}` `{torso}` = number of those limbs (halved when checking one side); attribute placeholders such as `{BODUnaug}`. Result rounded; evaluation failure = 1 |
| `chargenlimit` | Replaces `limit` during creation |
| `includeinlimit` | List of extra names that count toward the same cap. The item itself counts too |
| `limitwithinclusions` | Separate cap for that combined count (default = `limit`); the item's own count is still held to `limit`. No effect without `includeinlimit` |
| What is counted | By name or id, in the list matching the element name (qualities, metamagics, arts, powers, etc.). Ware: all depths, same side only when checking a side, skipping modular pieces. Techniques: the parent art's |
| `hide` | Not part of the checker: selection lists omit hidden entries (along with disabled books and, if drone mods are off, optional drone entries) |
| Ignore rules | Skips checker (flags, limits, both blocks) and the creation spell limit. Not the details filters |

- The limit counts element names: gear, armor, drugs etc. have no list, so a `limit` there is not enforced.
- Lifestyle quality entries are elements named `quality`, so they are counted against character
  qualities: the default never blocks repeats and `allowmultiple` is unused.
- Some selection forms can skip the limit (adept powers granted by a bonus, or an "ignore limits" caller).
## 5. When it is checked
| Moment | What happens |
|---|---|
| Building a selection list | Failing items are hidden (some forms let the user untick "limit list") |
| Accepting a pick | Checked again, with a message. Spell selection can be opened with requirements off |
| Raising a quality's level | Re-checked for each added level |
| Granted by a bonus (quality, art) | Checked unless the grant is marked forced; failure aborts the parent item |
| Cyberware | Checker skipped when upgrading or installing into a vehicle. Ware grades are filtered by it too |
| Metatype change | Chosen qualities whose blocks mention `metatype` or `metavariant` (not `metatypecategory`) are re-checked and **deleted** if failing |
| Re-applying a lifestyle | User-picked lifestyle qualities that fail are removed |
| Finishing creation | No general re-check. Only installed ware grades are re-tested and reported |
| Removing a prerequisite | Nothing is re-checked |

Not evaluated anywhere found: `required` on traditions (7 entries), so traditions are unrestricted.

**Other users of the same checker.** `costdiscount` blocks on qualities and adept powers'
`adeptwayrequires` use it to switch on a discount, not to permit a pick.

**Priority talent list** has its own evaluator: only `oneof` with `metatype`, `metatypecategory`,
`metavariant` (the last case-insensitive) is read; several `oneof` blocks are ORed; any match in
`forbidden` hides the talent. `allof` and other tags are ignored.
# SR6 fork
Same checker and filter code, so sections 1-5 apply; only the data differs. SR6 uses `quality`,
`metatype`, `metatypecategory`, `magenabled`, `resenabled`, `depenabled`, `power`, `attribute`
(`name`, `natural`, `total`), `oneof`, `allof`, and `onlyprioritygiven`; no attributes and no
details filters. See the empty `oneof` in section 1.
# SR4
## 1. Where it is checked
| Form | Reads | Ignore-rules honoured |
|---|---|---|
| Qualities | `forbidden`/`oneof`, `required`/`oneof`, `required`/`allof` | Yes |
| Metamagic and echoes | `required`/`allof` only: `metamagic`, `echo`, `metatype`, `quality` | Yes |
| Adept powers | `required`: `quality` only | **No** |
| Spells, vehicle mods | **Nothing** | n/a |

Structure for qualities matches SR5 (every `oneof` needs one hit, every `allof` needs all, any hit in
a `forbidden` `oneof` blocks). There is no `group`, `grouponeof` or details filter. An empty
`required` (1: Contaminate echo) passes. All names match exactly by name (no ids).

Consequences of the gaps:
- `spells` `required` (4, `metamagic`) is never enforced.
- `bodymin` (6), `bodymax` (2), `pilotmin` (2) are read by nothing.
- Metamagic `required`/`oneof` (2, e.g. Home Advantage) is never enforced.
- Metamagic form: all `metamagic` and `echo` entries are needed, but `metatype` entries, and
  `quality` entries, each pass if **any one** matches.
- Power form: all `allof` qualities and one `oneof` quality are needed, but a `oneof` result
  replaces an earlier `allof` failure (no current power has both).
## 2. Quality tags
| Tag (count) | True when |
|---|---|
| `quality` (1409, all blocks) | Owned quality of that name. The ignored (swapped-out) quality is skipped only in `forbidden` |
| `metatype` (176), `metatypecategory` (153), `metavariant` (1513) | Equals the character's value |
| `metagenetic` (6) | Any owned quality is flagged metagenetic in data |
| `inherited` (11) | **Never true**. In a `oneof` another option can satisfy it; Distinctive Style (in `allof`) cannot be taken |
| `careerkarma` (1) | Career karma >= value |
| `ess` (8) | As SR5 without `@grade`: `-3.0` means Essence < 3.0 |
| `skill` (3) | `name` skill's rating >= `val` |
| `attributetotal` (3) | `attributes` expression (`CHA+INT`) >= `val` (`val` occurs 7 times across these rows). Unaugmented values; LOG is never substituted (no current data uses it) |
| `skillgrouptotal` (1) | Ratings of the `+`-separated `skillgroups` (1) add to >= `val` |
| `streetcredvsnotoriety` (2) | Street Cred >= Notoriety |
| `damageresistance` (1) | BOD total + damage resistance bonuses >= value |
| `cyberwares` (4) | Matches among its children >= `count` (4) |
| `attribute` (handled, unused) | Attribute `name` total >= `total` |

Other SR4 tags: `allof` (54), `oneof` (397), `echo` (9), `metamagic` (24), `name` (3), `attributes` (3).

**`cyberwares` children** (only top-level ware, type not checked, so cyber and bio are one list):
| Child (count) | Adds |
|---|---|
| `cyberware` (3), `bioware` (1) | 1 per entry if a piece has that name |
| `cyberwarecontains` (7), `biowarecontains` (6) | 1 per entry if a name contains the text |
| `cyberwareplugin` (1) | 1 per top-level piece that has a direct plugin of that name |
| `cyberwarecategory` (3) | 1 per **every** piece in that category |

`@select` (3, on `biowarecontains`, also honoured on `cyberware` and the contains forms, not on
`bioware`): the piece's location/selection field must equal it. That field holds the chosen skill or
group for reflex recorders. Each entry counts once, so a repeated entry (Sharpshooter lists one
twice) can be satisfied twice by one item.
## 3. Details filters: none in SR4
## 4. Limits and flags
- Qualities: `limit` equal to `no` allows any number; **any other value, or none, means one copy**.
- `limit` on echoes, metamagic and powers is not read by the requirement checks. On vehicle mods it
  is display text ("Groundcraft Only") and is not enforced.
- No `includeinlimit`, `limitwithinclusions`, `chargenonly`, `careeronly`, `chargenlimit`,
  `onlyprioritygiven` or `hide` in SR4.
## 5. When it is checked
- At list building (optional "limit list" filter; qualities and metamagic) and on accept.
- Changing metatype is **refused** if a non-metatype quality has a `required` `oneof`/`allof` naming
  the current metatype or metavariant.
- No re-check on removal of a prerequisite or on finishing creation.
# UNCONFIRMED
1. Whether SR5 selection forms or add handlers separately stop duplicates of items with unlimited
   default `limit` (metamagic, echo, art, spell, power...).
2. Whether top-level ware's Essence cost (for `ess` `@grade`) includes its plugins' cost.
3. SR4: whether the `skill` rating includes modifiers, and whether knowledge skills are searched.
4. SR4: whether any check outside the requirement routines limits echo, metamagic or power copies.
5. SR4: whether bonus-granted qualities are checked.
6. SR5 lifestyle qualities: whether the lifestyle form stops duplicates by other means.
# Source index
Chummer5a (`vendor/chummer5a/Chummer/`)
- Checker `Backend/Static/SelectionShared.cs`: entry 93; flags 225; limits 320-650; forbidden 655;
  required 706; per-tag 853; art 1504; group 1367; rating attrs 2609; ware 2693, 3327; grouped 2965;
  quality 3032, 3076; gear/power/mods 3160.
- Filter `Backend/Static/Extensions/XPathNavigatorExtensions.cs:110`.
- Filter callers: `Forms/Selection Forms/` SelectGear.cs:1470, SelectCyberware.cs:1836 (skip rule
  1950), SelectArmorMod.cs:535, SelectWeapon.cs:560, 722; `Backend/Equipment/` Weapon.cs:14910,
  Vehicle.cs:5197, Gear.cs:6851; `Forms/Creation Forms/CreateWeaponMount.cs` 105, 278, 1076.
- Timing: `Forms/Character Forms/` CharacterCreate.cs 9750, 22846; CharacterCareer.cs:9172;
  `Forms/Character Creation Forms/` SelectMetatypeKarma.cs:460, SelectMetatypePriority.cs 1625,
  3246; `Backend/Equipment/` Lifestyle.cs:385, Cyberware.cs:13460;
  `Backend/Improvements/AddImprovementCollection.cs:7183`; `Backend/Uniques/Power.cs:3024`.
- Hidden entries `Backend/Character Settings/CharacterSettings.cs:6407`.

ChummerGenSR4 (`vendor/ChummerGenSR4/Chummer/`)
- frmSelectQuality.cs: 402 (limit), 429 (forbidden), 529 (oneof), 839 (allof).
- frmSelectMetamagic.cs:245; frmSelectPower.cs:255; frmCreate.cs 21515 (metatype), 2390
  (selection field).
