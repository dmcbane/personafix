# SR6 data from the user's own books

The SR6 rows of the `catalog` table come from two sources: the few SR6 entries of the Chummer6e
fork, and the user's own PDFs of the core book (`SR6`), the Companion (`SWC`), Firing Squad (`FS`), and the city chapters
of the core book's printings: Hong Kong (`HKG`), Berlin (`BER`) and Seattle (`SEA`).
Where both have an entry, the book wins. Firing Squad is optional: without its PDF the other two are
read as before. It prints most numbers twice, with the item and in the tables of p. 152-157, and
repeats armor of the core book. Differences are listed, and settled by a correction. What it repeats
unchanged is no entry of its own.

The books are copyrighted. **No entry, table or sentence from them may be committed**, in code,
tests or docs. Extracted files and corrections live in the ignored `vendor/sr6-book/`. This page
describes field names and their meaning only.

## Steps

| Command | What it does |
|---|---|
| `make extract-sr6-book` | Reads the PDFs in `vendor/6e-books/`, writes one JSON file for each kind to `vendor/sr6-book/`. Needs poppler (`pdftohtml`). Fails and lists every row it couldn't read. |
| `make check-sr6-book` | Compares those files with the PDFs, the fork, a second printing and repeated tables. Its output quotes the books: terminal only. |
| `make migrate` | Loads the files (`--sr6-book-path`). Without them it says so and uses the fork's data alone. |
| `make test-sr6-book` | Tests the extractor with invented entries. No PDFs needed. |

The extractor (`tools/sr6_book/`) uses `pdftohtml -xml`, not `pdftotext`, because it also gives
the font of each piece of text. The fonts tell a table heading from a cell and from running text.

### Another machine

Corrections are made by hand and git ignores them, so the PDFs alone don't give the same data. The
folders `corrections/` and `expected/` can't be made again by a script: keep a backup. Copy
the folder `vendor/sr6-book/` privately and run `make migrate`. To extract again there, copy at
least `vendor/sr6-book/corrections/`, add the PDFs, and install poppler.

### Corrections

`vendor/sr6-book/corrections/*.json` holds lists of corrections for misprints. Each names the
value it replaces and fails when that value is no longer there:

- `{"id", "field", "from", "to"}` changes one field. A field inside another is `outer.0.inner`.
  `"from": null` means the field is absent, `"to": null` removes it.
- `"resolves"`: the exact text of the problem this correction settles.
- `{"add": {…}}` adds a complete entry with its `kind`.
- `replaces` can be set to a list of fork names that are spelled differently from the book.
- `aliases.json` maps a name used in one table to the name used in another.

## Fields every entry has

| Field | Meaning |
|---|---|
| `id` | Source, kind and name, such as `sr6-<kind>-<name>`. Stable across runs. |
| `name`, `category`, `source`, `page` | As in SR5. `page` is the printed page number, as text. |
| `effectInProse` | The entry does something that only the book's text describes. The app can't apply it and should point to the page. |
| `notInBook` | Set by the loader on fork entries that cite these books but weren't found in them. |

An absent field means that the book gives no value.

### Prices and limits

| Field | Meaning |
|---|---|
| `cost` | Formula in the app's notation, as in SR5 (`Rating * n`, `FixedValues(…)`, `Variable(a-b)`), as text |
| `costText`, `availabilityText` | The cell as printed |
| `costIsAddedToParent` | The price comes on top of the item it is built into |
| `costMultiplier` | Multiplies the price of the item it modifies |
| `costExtra` | A further price in the same cell |
| `costPer`, `costPerMeters` | The price buys this many pieces, or metres |
| `costPerMonth`, `costPerYear` | For contracts; `cost` is then the monthly price |
| `costOfFocusMultiplier` | The price as a share of the focus it describes |
| `availability` | Number or formula, without the legality |
| `availabilityModifier` | Added to the availability of the item it modifies |
| `availabilityFromParent` | The same as the item it is built into |
| `legality` | `licence`, `illegal` or empty |
| `ess`, `capacity` | As in SR5; `[n]` takes up capacity, `n` provides it |
| `minrating`, `rating` | Lowest and highest rating, as in SR5 |
| `rated` | It has a rating, but the table doesn't say which ones |
| `ratingIs` | `force` when `Rating` in the formulas stands for a Force |
| `…ByRating` | A list with one value for each rating from 1 |
| `isGroup`, `group` | A printed group heading, and the heading an entry stands under |
| `alsoCategory` | A second table that lists the same entry |

## Priorities: `priorities/priorities`

One entry for each letter and column. They replace the fork's priorities completely.
`category` is `Heritage`, `Attributes`, `Skills`, `Talent` or `Resources`; `value` is the letter.

| Category | Fields |
|---|---|
| Heritage | `adjustmentPoints`; `metatypeNames`: names of the core metatypes allowed |
| Attributes | `attributePoints` |
| Skills | `skillPoints` |
| Talent | `talentOptions`: list of `{name, attribute, rating}`, `attribute` being `MAG` or `RES`; both absent for the mundane option |
| Resources | `nuyen` |

For other metatypes, use their own `adjustmentPoints`: a letter with `null` isn't allowed.

## Metatypes: `metatypes/metatypes`

`category` is `Metahuman`, `Metavariant` or `Metasapient`.

| Field | Meaning |
|---|---|
| `metatypeOf` | The metatype a metavariant belongs to |
| `karma` | Customization Karma it costs, as text |
| `karmaByOption` | The prices when the book gives one for each variation |
| `attributes` | `{bod, agi, rea, str, wil, log, int, cha, edg[, mag]: {min, max}}` |
| `attributesAdjusted` | The book marks a limit with a footnote about the variation chosen |
| `racialQualities` | List of `{text, name, level?, detail?, qualityId? or powerId?, unresolved?}` |
| `adjustmentPoints` | `{A…E}`: points at that priority, `null` where it isn't available |
| `averageHeightM`, `averageWeightKg` | Averages |
| `otherSpelling` | The name in the book's second table |

In `racialQualities`, `text` is the printed item, `level` and `detail` its number or choice,
`qualityId` the entry in `qualities/qualities`, `powerId` the one in `critterpowers/powers`.
`unresolved` means that no entry has that name. A quality called `Movement` holds movement rates.
An entry can have its own `play`, `tests`, `weapon`, `rules` and `option` (which kind of the quality),
which count instead of those of the quality or power. `comesWith` of a critter is the same list.

Related kinds:

- `metatypes/infected`: `infectedAs`, `metatypeOf`, `maximum` (highest value of each attribute).
- `metatypes/infectedpowers`: optional powers with `karma`, `perLevel`.
- `metatypes/changelings`: `karma`, `metatypesText`, `positiveQualities`, `negativeQualities`
  (lists like `racialQualities`).

## Skills: `skills/skills`

`attribute` (as `AGI`), `otherAttributes` (used in the cases the text describes), `untrained`
(true or false), `specializations`, `freeSpecialization` (the player names one).

## Qualities: `qualities/qualities`

`category` is `Positive`, `Negative` or `Path Event`. `karma` is signed text as in SR5: negative
qualities have a minus.

| Field | Meaning |
|---|---|
| `perLevel`, `minLevel`, `maxLevel` | `karma` is for each level |
| `karmaPer` | `karma` is for each of these |
| `karmaFrom`, `karmaTo` | Range of possible values; there is no `karma` then |
| `allergenKarmaModifier`, `severityKarmaModifier` | Added to `karmaTo`, one from each |
| `prices` | List of `{label, karma}`, for a quality with a price for each kind |
| `karmaByOption`, `karmaVaries`, `karmaText` | Several prices, or a price that depends on the text |
| `karmaNotInTable`, `karmaMissing` | The table, or the whole book, gives no number |
| `metagenic`, `metagenicCategory`, `infected`, `qualityPath` | Which list it belongs to |
| `withdrawalTime`, `footnote` | From the quality's own table; the name has a mark |

### Effects the app applies

The extractor finds no `effects`. `vendor/sr6-book/corrections/quality-effects.json`, written by
hand, adds them to qualities, and the app applies them. A field the app doesn't know is an error. Numbers count once for each level.

| Field in `effects` | Meaning |
|---|---|
| `skillMaximum`, `attributeMaximum` | Added to the highest rating of the skill or attribute chosen for it |
| `noRanks` | The chosen skill can't be learned |
| `physicalBoxes`, `defenseRating` | Added to the physical monitor and the defense rating |
| `nuyenPerKarma` | What a point of karma buys at creation |
| `attributesAtMaximum`, `skillsAtMaximum` | How many can start at their highest; 0 forbids it |
| `maxima` | Added to the highest rating of attributes, by field |
| `smallMonitor` | The physical monitor has 6 boxes and half of Body |
| `essenceTimes` | Augmentations take this many times the Essence |
| `essenceFree`, `essenceAtMost` | Hundredths of Essence that further augmentations don't take, once no more is left than the other says |
| `loyaltyMaximum` | No contact can be more loyal |
| `languageKarma`, `languageLevels` | Karma for a new language and for each further level, and how many levels there are |

If something in the text is still not applied, keep `effectInProse`: the sheet then points to the
page. `vendor/sr6-book/expected/characters.json` holds the printed characters, and how to pay for them,
that the ignored test `sr6_samples` compares with.

### Who may have a quality, paths and the Infected

`arts`, on qualities, critter powers, `metatypes/infectedpowers` and `metatypes/changelings`. An
unknown field is an error.

- Who may have it: `needs` (`{id, name, level}`), `forbids` (ids; one of the two says so),
  `forbidsWare` with `allowsWare` (kinds, categories or ids), `onlyGrade`, `mindsCyberware` (only a
  warning), `essenceAtMost` (hundredths), `creationOnly`, `playOnly`, `mundane`, `specialized`,
  `minorActions`, `mostLoyalty`, `choiceNeeds` (by choice: `magic` or `resonance`), `leastMaximum`.
  `suits` lists the usual metatypes; others get a warning.
- What it costs: `buyOff`, `notDoubled`, `paysLater`.
- What it does: `effects` like those of gear, `optionEffects` by choice, `weaponOf` (id of the
  quality whose choice is the weapon it works with), `weapons` (natural ones), `notes` for play.
- What is chosen: `asks` and `answers`. For a collective of changelings `parts`:
  `{part, options}`, where `part` is the name in its list of qualities.
- `infectedPower`: only the Infected can have it. `infection`: `strain`, `attributes`,
  `mostEssence` (times the usual) and `months` (per point lost) for those who live on Essence,
  `free` and `optional` (ids of powers), `awakens`, `ifAwakened`, `others` and `othersKarma` (more
  metatypes, and what that adds), `ends` (ids of qualities).

The extractor adds `infectedMaximums`, the highest attributes by metatype, to each infection. The
app adds `picks`: what the player chose, the magic from before, and the Essence now.

`qualities/options` holds more things to pick for a quality that has `rules.pick.options`: each entry
is one, by its `name`, and `optionOf` is the id of the quality. So a book can add to a quality of
another book, for those who use both.

`qualities/paths` holds the steps of quality paths, all written by hand: `path` and `step` with
`when` (for the player to judge), `needs`, `needsAny`, `forbids`, `expert`, `drops`, `gains`
(`{id, levels, named, ifMissing, attached}`), `karma` (less than 0: received), `karmaWith` (percent
for those who have a quality), `openKarma`, `nuyenAtLeast`, `buys` (`{credit, buyOff}`), `asks`,
`options`, `weapon`. In `named` the answer becomes the quality's choice; what is `attached` goes
when the first quality does.

### What things do in play

`corrections/sr6traits-effects.json` adds these to qualities, powers, implants, gear, drugs, mentors,
metamagics, accessories and ammunition. The types are in `crates/core/src/engine/sr6_traits/data.rs`.

- `bonuses`, on a quality only: what `effects` are for gear (see below), for each level with
  `perRating`.
- `weapon`, on a quality only: a natural weapon with the fields of one from the shop.
- `play.lines`: something to remember. `at` says where it is shown: names of skills and of other tests,
  attributes, `choice` for what was picked, or a place such as `Edge` or `Damage` (`PLACES` in
  `play.rs`). `edge` is Edge gained then; `noEdge` says that none can be used. With `dice` it is a switch
  next to the test instead, or always counted with `always`.
- `play.states`: a state that the player switches on, such as being ill, with its `dice`, the attributes
  it is for (`only`), tests it isn't for (`except`), and more dice for each further `step`.
- Lines and states can be for some `levels`, or for one `option` of a price such as how bad it is.
  Texts stay under 90 characters. `{choice}`, `{option}` and formulas such as `{Rating * 2}` are
  filled in.
- `rules.pick` asks the player for something: `what`, and `options` to choose from. `rules.times` is how
  often the quality can be had. `rules.variant` says that brackets in the name ask nothing.
- `prices`: a list of `label` and `karma`, for a quality with several ways to have it.

The ignored test `sr6_unapplied` counts what is still not applied, kind by kind. The numbers in it can
only go down.

### What gear does

`corrections/gear-effects.json`, also written by hand, adds `rules` and `effects` to everything that
can be bought. Unknown fields are errors here too. The fields and what they mean are in
`crates/core/src/engine/sr6_gear/data.rs`:

- `rules` say how an item is used: what goes in it (`holds`, `fits`, `mounts`, `includes`), where it
  is worn (`wornOn`), the skill and ammunition of a weapon, and what the player picks for it.
- `effects` is one effect or a list. `when` is `always`, `wireless` or `active`; `perRating`
  multiplies its numbers. Effects of one `group` don't add up. One that is `alone` doesn't add up
  with any other, except those with `addsWhenWireless` that are wireless.
  `chosenWeapon`, `chosenWeaponDamage` and `chosenWeaponRating` (at the `ranges`) are dice, damage
  and attack rating for the one weapon picked for it, by name.
- With `effectInProse`, the sheet points to the page until there are `effects`. `rules.plain` says
  that nothing in the text changes a number, `rules.partly` that some of it isn't applied.

After changing corrections: `make extract-sr6-book` and `make migrate`.

### What things do in the Matrix

`corrections/sr6matrix-effects.json`, written by hand as well, adds `matrix` to programs, devices,
implants and qualities. An unknown field is an error. The fields and what they mean are in
`crates/core/src/engine/sr6_matrix/data.rs`. A program bought in the shop takes the `matrix` of the
program picked for it. `partly` makes the sheet point to the page while the program runs.

It also adds the kind `matrix/actions`. An entry's `action` says who may do it (`access`), what is
rolled (`skill`, `attribute`), what it is against (`defense` for personas, `otherDefense` for devices
and hosts, `against` when it isn't a persona's), and more: see `ActionFacts` in
`crates/core/src/engine/sr6_matrix/actions.rs`. The app has no list of its own.

For technomancers:

- a complex form has `form`: the skill, what it is `against`, a `threshold`, a `summary`, and what it
  does to the persona while it lasts (`raises`, `noise`, `program`); see `FormFacts` in `emerged.rs`,
  in the same folder. `rules.pick` says what it is learned for. A form without `fadeValue` has none.
- an echo has `matrix`, and `most`: how often it can be taken with the same choice. An entry without
  `most` can't be taken.
- a sprite has `powers`, each with its `name`, `test`, `against` and `summary`.

For riggers there is the kind `programs/autosofts`. An entry's `autosoft` says which `attribute` of the
drone it goes with, which `test` it is for, and whether it is `specific` to one drone or weapon; the
player's choice then names that after a colon. A console has `matrix.console`, and a vehicle that can
be jumped into has a part whose `matrix.gives` has `jump in`.

A help of a program has a few more fields: `offered` (the actions it can be picked for: `any`,
`illegal` or `damage`), `anyDice`, `resists`, `riggerDice` and `moreDamage`. The choice of a complex
form that stands in for an autosoft starts with `Autosoft: `.

### What Edge buys

`corrections/sr6net-effects.json` adds the kind `edge/uses`; those of Firing Squad are read from its
PDF with their `cost` and `with`. Its `category` is the heading, and its
`edge` has `cost`, `when` (`before` or `after` the roll, or `any`), `with` (the action it goes with),
`needs` (`Matrix Edge`, `Resonance`), `many` (can be paid for several times), `burn` (costs a point of
the attribute), `does` with `amount` (what the app does itself: `stun`, `physical`, `initiative`) and
`summary`. What can be written is in `crates/data/src/sr6_edge.rs`.

## Combat

`weapons/weapons`:

| Field | Meaning |
|---|---|
| `damageText`, `damageValue`, `damageType` | As printed; its number or formula; `P` or `S` |
| `damageElement`, `flechette`, `damageSpecial` | Electricity; flechette; more in the text |
| `attackRatings` | Five values for close, near, medium, far and extreme range; `null` can't attack there |
| `attackRatingsText` | As printed |
| `firingModes`, `firingModeNotes` | List of modes, and what the brackets say about one |
| `magazines` | List of `{rounds, load}` |
| `skillSpecialization` | Specialization the weapon falls under |
| `maxRangeMeters`, `footnote` | Limit from a footnote; there is a footnote |
| `otherDamage` | `S` or `P` damage that it can do instead, as with `7S/9P` |
| `damageUpTo` | The most it can do, when a range is printed; `damageValue` is the least |
| `ammoText`, `firingModesText`, `capacityText` | As printed, when the app can't read it as a list or a number |
| `magazineCount` | How many magazines of that kind it holds at once |
| `partOf`, `soldAs` | Built into another weapon; the kind of the entry that carries the price |
| `blastDamage`, `blastRadiusM` | Damage by distance from the centre, each like the damage fields |
| `attackRatingModifier` | Added to the launcher's attack ratings |

`weapons/ammunition`: `attackRatingModifier`, `damageModifier`, `damageType`, `damageElement`,
`attackRatingModifiers` (one for each range, instead of the single one), `costMultiplier` (on the price in `weapons/ammunitionprices`, which has `weaponClasses`).
`weapons/accessories`: `mounts`, empty when it needs none.
`weapons/mods`: what is built into a weapon and takes a slot of it (Firing Squad p. 56-68). Written by
hand in `corrections/`, as `rules` and `effects`:

| Field of `rules` | Meaning |
|---|---|
| `modSlots` | Of a weapon: its slots. Without it the sheet says that the data has no number |
| `slots`, `freeOn` | Of a part: slots it takes, 1 if nothing is said; weapons on which it takes none |
| `addsMounts` | Places for accessories that it adds |
| `needsPart`, `notWith`, `oneOf` | Parts of which one has to be there, that can't be, or of which there is one |
| `holderPrice`, `holderAvailability` | What the weapon's own price is multiplied by; its availability |
| `wholePrice` | Of any part: what the price of the item it is in, with everything in that, is multiplied by |
| `setsRating` | Its rating counts instead of a bow's, up to twice that |
| `magazineAdds`, `magazineTimes`, `needsLoad` | More rounds for each rating, or times as many; for which magazines |
| `strengthAtMost` | The weapon takes no more Strength than this |
| `pick.setting` | The choice is a setting that can be changed in play |

Their `effects` can have a `setting` or be `on` some weapons only, and change `damage`, `damageType`,
`damageElement` and the ranges (`addsRange`, `dropsRange`). With `ranges`, `attackRating` counts at those.
Parts that a weapon was sold with (`includes`) take no slot and don't change its printed numbers.

`armor/armors`, `armor/mods`: `defenseRating` is added to the wearer's defense rating,
`socialRating` to Charisma for comparing Social Ratings (Firing Squad p. 50).

Tactical networks (Firing Squad p. 89-91) are `gear/gears`. In `matrix`, `network` marks the device and
`app` what runs on it. Whoever has the best network that is wireless is linked: its `effects` and `play`
count, and those of the apps that run. `sharesRating` adds half its Device Rating to the Firewall of a
cyberjack or console, `offeredDice` are dice for the actions of `offered`, and `onPart` in an effect names
parts that a weapon needs for it.

`martialarts/martialarts` and `martialarts/techniques` (Firing Squad p. 96-106): `cost` is in nuyen and
`learningTime` as printed. The rest is in `art`:

| Field of `art` | Meaning |
|---|---|
| `karma`, `categories` | Its price; what a style teaches, or what a technique belongs to (`General`: any style) |
| `signature` | Of a style: `id` and `choice` of the technique that comes with it, whatever its category |
| `picks` | Of a technique: what it can be learned for, once each |
| `requires` | Techniques that have to be known first, by id. One that comes with a style needs none |
| `lessEdge`, `freeEdge` | Entries of `edge/uses` that cost a point less, but at least 1, or nothing at all |

What a technique does is in `effects` and `play`, like for anything else. It counts once, even if two styles
come with it.

## Equipment

`gear/gears`: `deviceRating`, `attack`, `sleaze`, `dataProcessing`, `firewall`, `programSlots`,
`maxNuyen` (what it can hold), `bondingKarma` (formula), `byRating` (prices for spans of ratings,
each with `minRating` and `maxRating`).
`gear/sensorfunctions`: `maxRangeMeters`, `maxRangeText`. `gear/sensorpackages`: `maxSensorRating`.

`cyberware/cyberwares`, `bioware/biowares`: `limb`, `obvious`, `bodyBonus`, `defenseRating`,
`unarmedDamage`, `unarmedAttackRatingModifier`, `vrInitiativeDiceByRating`.
`cyberware/grades`: `essMultiplier`, `costMultiplier`, `availabilityModifier`.

`vehicles/vehicles`: `handlingThreshold`, `handlingThresholdOffRoad` (higher is harder,
unlike SR5's `handling`), `acceleration`, `speedInterval`, `topSpeed`,
`bodyRating`, `armorRating`, `pilotRating`, `sensorRating`, `seatCount`, `seatCountSecond` (the
number after a slash), `isDrone`, `similarModels`, `otherMode` (`handling`, `acceleration`, `speedInterval`,
`topSpeed` as printed, for another way to move). A field that isn't there: it has none. `vehicles/mods` have prices only.

## Magic and Resonance

| Kind | Fields |
|---|---|
| `spells/spells` | `range`, `area`, `type` (`P` or `M`), `duration`, `drainValue` (a number, not SR5's formula), `damageType`, `damageSpecial`, `keywords`; rituals: `threshold`, `keywords` |
| `powers/powers` | `points`, `levels` as in SR5; `pointsBySkill`; `activation` |
| `traditions/traditions` | `traditionAttribute`, `drainAttributes` |
| `mentors/mentors` | `similarArchetypes`, `adeptPowers`: `{name, levels or count}` given free |
| `traditions/spirits` | Attributes as formulas of `F`; `walkM`, `sprintM`, `sprintPerHitM`, `actions`, `conditionMonitor`, `initiative`, `astralInitiative`, `defenseRating`, `skillList`, `powerList`, `optionalPowerList`, `weaknessList`, `attacks` |
| `critterpowers/powers` | `type`, `action`, `range`, `duration`; also holds the sprite powers |
| `critters/metatypes` | Animals and the like, all from corrections: `attributes` by code (numbers, or formulas with `F`, the number rolled with the dice in `ask`), `initiativeDice`, `majorActions`, `monitors` (2: both; else only that of Body), `movement`, `skills`, `comesWith`, `attacks`, `optional` (powers to choose) |
| `metamagic/metamagics` | `adeptsOnly` |
| `complexforms/complexforms` | `fadeValue`, `duration` |
| `streams/spirits` | Sprites, as formulas of the level `L`: `attack`, `sleaze`, `dataProcessing`, `firewall`, `res`, `initiative`, `skillList`, `powerList` |
| `echoes/echoes`, `programs/programs` | Names only |

### What magical things do

Written by hand, like `effects`: `magic` in the entry, and `rules.pick` where something is chosen.
A field that isn't listed here is an error.

- Powers: `skillsAtPoints` and `pointsOtherwise` (hundredths) when the price depends on the skill;
  `rolled` when Magic and its level are rolled; `drainPerLevel`, `initiativePerLevel`.
- Spells: `coversArea` and `canCoverArea` when the range doesn't say so, `shiftArea`,
  `drainPerHit` for each net hit used beyond the first, `attackRatings` added to Magic by range.
- Metamagics: `drainDice` and `shieldDice` add the grade; `powerPoints`; `repeatable`.
- Foci: `focus` says what each type helps with: `spells`, `rituals`, `counterspelling`,
  `sustaining`, `preparations`, `disenchanting`, `drain`, `magic`, `summoning`, `banishing`,
  `power`, `weapon`, or `told` for what isn't applied. The choice is written "type: kind", and the
  type `""` is that of a focus with only one. `bondingKarma` is a formula.
- Qualities: `forbids` (ids of metamagics), `sustains` (spells a level) up to `sustainsDrain`,
  `hasMentor`.
- Mentor spirits: `mentor` with `edge` (one is chosen), `knowledge`, `more`, `magician`, `adept`
  (a list of sets of powers, one set is chosen), `drawback`, and `resisted` if it can be rolled
  against.
- Spirits: `ratingIs` is `force`. Their formulas use `F`.

The app adds two of its own when something is chosen: `given`, the power in a focus, and `powers`,
those that a mentor spirit can give. A preparation keeps the data of its spell, with `ampUp` and
`moreArea` in `magic`.

A ritual that uses a spell has `magic.ritualOf`, the category of that spell. What is spent by the dram
has `magic.reagents`.

## Everyday life

- `drugs/drugs`: `vector`, `speedText`, `durationText`, `power` or `powerText`, `modifiers`
  (`{value, dice, target}`), `statuses`, `damageTypes`.
- `lifestyles/lifestyles`: `cost` for a month. `lifestyles/components`: `level`, `lp` (lifestyle
  points). `lifestyles/qualities`: `lp`, `perLevel`, `maxLevel`, `lpOptions`, `lpByOption`.
  `lifestyles/points`: `points`, `level`, `cost`; `eachPointAbove` for the open end.
- `contacts/contacts`: `connection`, `type`, `alsoTypes`, `alsoTypesText`, `similarContacts`.
  `contacts/groups`: `connection`, `type`, `membership`, `scope`, `resources`, `magic`, `matrix`.
  `contacts/types`: names only.

## Other ways to build a character

- `creation/methods`: the numbers of each method, named after what they count. The hand-written
  `corrections/sr6create-effects.json` adds what the extractor can't read: `talentOptions` (as in the
  priority table), `learnedCost`, and for the life path `lifePath`: the numbers of the first three
  modules, the types of contacts and how many modules an adult life has. A method without them isn't
  offered.
- The same file adds to `lifemodules/modules`: `needsQuality` (the quality that comes with it isn't
  optional), `knowledgeOptional`, `martialArts`, and `qualityPath`, the name of the path that can
  start with it. The option `tradition attribute` stands for the one that a tradition adds to
  Willpower. `crates/data/src/sr6_life.rs` reads them; an option it doesn't know is an error.
- `lifemodules/modules`: `choices` (`{choose, bonus, options}`; an option may be an amount of
  nuyen), `nuyen`, `contactPoints`, `contactTypes`, `knowledgeSkills`,
  `knowledgeSkillSuggestions`, `languageRanks`, `requires`, `precededBy` (modules that should come
  first), `mayAcquireQuality` (kinds of quality), `alignments`, `linesInProse` (grants that only
  the text describes).

`creation/levels`, written by hand in `corrections/sr6rest-effects.json`, holds other levels of play.
An entry's `level` changes the ways above that it has a number for, and each becomes one more way to
choose from: `priorities` (the five letters), `sum` with `highest`, `characterPoints`, `modules`,
`karma` or `rowsLower` (with the usual letters), `anyAvailability`, `legalOnly` with
`illegalAllowed` (categories). Its rules are in `crates/data/src/sr6_levels.rs`. Without an E among
the letters, the lowest one is also for the mundane; the book doesn't say.

A quality's `tests` are rolls it gives, shown as powers in play: `name`, `dice` (codes of attributes,
or `ESS`), `plus`, `times`, `against`, `text` and `kind` (`steady`: damage takes no dice, `heals`:
gives back its hits and Body, `value`: only a number). A state in `play.states` can have
`attributes`: what each step adds, by code. An entry with `play` no longer shows `arts.notes`.

`magic/objects` holds the kinds of lifeless things that resist magic: `object` with `rating`,
`orMore` and `suchAs`. A spell's `objectResistance` is `always`, or `sometimes` if it can be cast on
the living too.

The Companion's ready-made equipment packs are lists in running text, so they aren't extracted but added
by hand in `corrections/sr6swc-packs.json`, kind `packs/packs`: `nuyen` and `essence` (hundredths) as printed,
`things` (`id`, `rating`, `quantity`, `choice`, `grade`, `mount`, `throwback`, and `parts` in the same form;
`there` means that it came with its holder), `lacks` for what no book of the catalogue has, and `remarks`.

A city's qualities have `karma`, or `prices` if the book prints two; the label of the price, `Cost` or
`Bonus`, says whether a quality is positive. What they do is in `corrections/sr6city-traits-effects.json`.
What a city sells is in the same kinds as other goods, and `corrections/sr6city-gear-effects.json` says what it
does. `costFor` is the time a price is for, `holderPercent` a price printed as a share of the armor, `size` and
`armorRating` belong to things that aren't worn.
In a quality's `arts`, for things that aren't dice: `contact` (`name`, `archetype`, `loyalty`,
`connection` or `connectionByOption`, by the label of the price), `raisesConnection` (the same labels;
the quality's choice is the name of the contact), `knowledge` (`name`, `category`, `native`),
`attributes` (levels for good, by name; never above the maximum or below 1), `monthly` (nuyen added to
each month of a lifestyle) and `magicUsers` (not for adepts or the mundane). In its `magic`,
`sustainPenalty` is what each sustained spell takes on top of the usual dice.
`crates/core/src/engine/sr6_arts/brought.rs` applies them.
