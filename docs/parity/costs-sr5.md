# SR5 belongings: what they cost during creation

How Chummer5a totals the nuyen a character has spent while being built, described independently
for a clean reimplementation. Read from the source at commit `3799b8a19` (version 5.226, "HEAD"
below); line numbers drift, so treat citations as starting points. `UNCONFIRMED` = not verified in
the source. **Quirk** = looks like a mistake; decide deliberately whether to copy it.

Names in `code` are the XML fields of a `.chum5` file or of the data files. Paths are relative to
`Chummer/`. EQ files are in `Backend/Equipment/`: CY `Cyberware.cs`, GE `Gear.cs`, WE `Weapon.cs`,
WA `WeaponAccessory.cs`, AR `Armor.cs`, AM `ArmorMod.cs`, VE `Vehicle.cs`, VM `VehicleMod.cs`,
WM `WeaponMount.cs`, DR `Drugs.cs`, LS `Lifestyle.cs`, LQ `LifestyleQuality.cs`. CH is
`Backend/Characters/Character.cs`, CC `Forms/Character Forms/CharacterCreate.cs`.

Verification status (section 11): the item rules reproduce all 27 saved characters exactly, once
lifestyles are priced by the formula of the builds that saved them (section 8.6). The current
lifestyle formula (8.1-8.5) has no sample saved by a current build. Section 10 lists the rules no
sample exercises.

Chummer has synchronous and asynchronous copies of most calculations. The creation form uses the
asynchronous ones (`Character.CalculateNuyenCreateModeAsync`, CH:39242), so those are specified.

## 1. The pool and what is left

### 1.1 Pool
`Character.TotalStartingNuyen` (CH:39063, async 39083):

    pool = chargenkarmatonuyenexpression + Nuyen effects - the "Stolen" share of Nuyen effects

- The expression defaults to `{Karma} * 2000 + {PriorityNuyen}`; attribute names may be used too.
- `{PriorityNuyen}` = root `startingnuyen` (the resources row).
- `{Karma}` = root `nuyenbp`, held between 0 and the cap both on load and on edit (CH:39368, 10900).
- cap = max(0, setting `nuyenmaxbp` + `NuyenMaxBP` effects). No cap with ignore-rules or an
  `UnrestrictedNuyen` effect (`Character.TotalNuyenMaximumBP`, CH:39461).
- Nuyen effects = sum of enabled `Nuyen` improvements. Data examples (`qualities.xml`): one quality
  gives 5000 and lowers the cap by 1; one raises the cap by 30; one gives 10000 marked `Stolen`.

### 1.2 Remainder

    left = pool - (cyberware/bioware + armor + weapons + gear + vehicles + drugs + lifestyles)
                - 10,000 for each initiation grade with `schooling`

Each sum runs over the top-level entries of `cyberwares`, `armors`, `weapons`, `gears`, `vehicles`,
`drugs`, `lifestyles` (CH:39191, 39242). A negative remainder means overspent.

- Whether something is `equipped` or has wireless on does not affect its price.
- No Street lifestyle is charged during creation; one is only added on entering career mode.
- **`stolen`** matters only if the character has a nonzero `Stolen` Nuyen allowance. Then stolen
  items are summed separately and taken from the allowance; everything else is taken from the pool.
  Lifestyles and schooling always come from the pool. With no allowance, items marked `stolen` are
  charged like any other.

### 1.3 The saved root `nuyen`
**Do not trust it in files from current builds.** HEAD writes the stored field as it is (CH:5303)
and creation no longer refreshes it. It is set to the resources row when priorities are chosen
(`Forms/Character Creation Forms/SelectMetatypePriority.cs:1748`), and on entering career mode
(CC:23726) to min(left, setting `nuyencarryover`) + max(0, lifestyle starting nuyen).

Builds up to somewhere between 2022-09 (`88c7511ce`) and 2024-01 (`93248b082`) stored the remainder
of 1.2 there. All samples are from 2018, which is why they can be used as a check. An importer
should always recompute the remainder.

## 2. Rules shared by every item

### 2.1 Cost expressions
- Empty = 0. A leading `+` is dropped. A plain number is used as it is.
- `FixedValues(a,b,c)` picks by rating: rating 1 or below gives the first, past the end gives the
  last. Commas inside nested parentheses do not separate values. It can be embedded in a longer
  expression (`Backend/Static/Extensions/StringExtensions.cs:7938`, 8395).
- Otherwise names are replaced by values (with or without braces) and the result is evaluated with
  `+ - *`, `div`, parentheses. Replace longer names first: `Parent Gear Cost`, then `Gear Cost`,
  then `MinRating`, then `Rating`.
- Evaluation is in doubles, converted to decimal at about 15 significant digits.
- Everywhere, `Rating` is the item's effective rating, and attribute names are allowed.
- `Variable(low-high)` in the data is a price the buyer chooses. The saved `cost` holds the number.
- Purchase options are baked into the saved `cost`: "free" writes `0`, do-it-yourself gear writes
  `(cost) * 0.5`, a used vehicle writes its used price. An evaluator needs no rule for them.

### 2.2 Effective rating
The saved `rating` is held between `minrating` and `maxrating` **every time it is read**, not just
at purchase. Two samples have ware saved above its maximum and one has a rated armor saved with
maximum 0; all are charged at the limited value.

| Item | Rule |
|---|---|
| Cyberware, bioware (CY:5669) | max(min(`rating`, max), min). Blank `maxrating` = 0. Blank `minrating` = 1 if max > 0, else 0 (async; the sync copy gives 1 always) |
| Gear (GE:3554) | max(min(`rating`, max), min). A minimum of 0 or blank becomes 1 when max > 0. Bounds may use `Parent Rating` (parent gear, armor or ware) |
| Weapon (WE:3003) | max(min(`rating`, max), min); blank max = unlimited, blank min = 0 |
| Armor, armor mod, weapon accessory (AR:1548, AM:985, WA:1240) | min(`rating`, max). Blank max = unlimited, **but `0` means 0** |
| Vehicle mod (VM:1181) | min(`rating`, max). Blank = 0. `qty`, `Seats`, `Body` stand for the wheel limit, total seats and total Body. Also limited by the vehicle's maximum for the attribute raised (Armor, Handling, Speed, Acceleration, Sensor, Pilot) |

- **Quirk:** the sync and async gear copies disagree on a blank `maxrating`: unlimited in one, 0 in
  the other (GE:2764 vs 2780). In the async copy a rated price without a maximum becomes the price
  at rating 0. No shipped gear is affected.
- **Quirk:** a "Ruthenium Polymer Cloak" saved by the 2018 build has `rating` 4 and `maxrating` 0,
  so `4000 * Rating` costs nothing. HEAD does the same with that file, although its data now gives
  maximum 4 to a newly bought one.
- A `Sensor Array` that came with a vehicle uses the vehicle's Sensor as its rating.

### 2.3 Black market discount
`discountedcost` = True multiplies the item's **own** price by 0.9. It never reaches children, which
carry their own flag. Purchase dialogs offer it when a `BlackMarketDiscount` effect covers the item.
Where a child's price refers to its parent's price, the parent's discount is already in it, except
where noted.

The settings that make Restricted or Forbidden items dearer (`multiplyrestrictedcost`,
`multiplyforbiddencost`) are applied by the purchase paths, not by any total here, so the
creation remainder ignores them.

## 3. Cyberware and bioware
`Cyberware.CalculatedTotalCost` (CY:10411), `CalculatedTotalCostWithoutModifiers` (CY:10427, async
10663), `ProcessCostExpression` (CY:9898).

    ware(item, G) = expr x G x (0.9 if discountedcost) x (genetech if geneware)
                  + sum of ware(child, G) + sum of gear totals + sum of drug costs
    total(root)   = ware(root, root's grade cost) x (0.9 if `suite`)

- **The root's grade applies to the whole tree.** A child's own `grade` and `forcegrade` do not
  matter to its price. Gear and drugs inside get no grade multiplier.
- A child whose `capacity` is `[*]` is skipped together with everything inside it.
- The suite discount is applied once, at the root, and covers gear inside.
- The root's grade is `forcegrade` if not blank, else `grade` (CY:6710). Geneware uses `None`. On
  load, geneware with another forced grade has the value refreshed from the data (CY:2709).
- Parts that come with an item have `cost` `0` and a `parentid`. The zero is what makes them free.
- Modular connectors have no special rule: the attached limb is an ordinary child, priced at the
  connector's grade.

| Grade | x | Grade | x |
|---|---|---|---|
| None, Standard, Standard (Burnout's Way) | 1 | Deltaware | 2.5 |
| Used | 0.75 | Gammaware | 5 |
| Alphaware | 1.2 | Omegaware | 0.75 |
| Betaware | 1.5 | Greyware (cyberware only) | 1.3 |

"(Adapsin)" twins cost the same. Read the values from `grades/grade/cost` in each data file.

Variables:

| Name | Value |
|---|---|
| `Rating`, `MinRating` | effective rating; evaluated `minrating` |
| `Parent Cost` | the parent's cost expression, before grade; for ware in a vehicle mod, the mod's own price (its real price even when the mod is `included`) |
| `Gear Cost` | sum over gear directly inside of own price x `qty` / `costfor` (not what is nested in it), plus drugs |
| `Parent Gear Cost` | the same for the parent |
| `Children Cost` | sum of the children's **complete** totals (graded, with their own contents), leaving out the item being priced |

- A chemical gland costs `20000 + (99 * Gear Cost)` and its gear is charged as well, so the chemical
  comes to 100 times its price.
- A child price starting with `*` means: parent's pre-grade price x (value - 1) x the child's
  discount, and the child's own children are ignored. No shipped item uses it.

### 3.1 Customized cyberlimbs
Customized Agility/Strength cost `(Rating - MinRating + 1) * 5000`, with
minimum `{AGIMinimum}+1` / `{STRMinimum}+1` and maximum `{AGIMaximum}` / `{STRMaximum}`. Files from
before 5.225.443 spell these `MinimumAGI`, `MaximumSTR` and so on (CY:2581).

**`Minimum` here is not the metatype's minimum.** It is the enclosing limb's `minagility` or
`minstrength` (CY:6176), which is **3** when the field is missing. So the first paid step is rating 4
even for a troll. Walk up the parents to the nearest item of category `Cyberlimb` or with a limb slot.
`Maximum` is the character's total maximum for the attribute, including effects such as Exceptional
Attribute or metavariant changes.

| Where | `AGIMinimum` / `STRMinimum` | `AGIMaximum` / `STRMaximum` |
|---|---|---|
| Limb on the character | limb's `minagility` / `minstrength` (3) | character's total maximum |
| Directly in a vehicle mod such as Drone Arm | max(1, Pilot) / max(1, Body) | max(1, maximum Pilot) / max(1, 2 x Body) |

Maximum Pilot is twice the base Pilot for drones when the drone limit setting is on, otherwise
unlimited (VE:4467). A limb item inside a vehicle uses the vehicle's Body for its strength minimum.

Example: Used arm (15000), AGI 6 and STR 6: (15000 + 3 x 5000 + 3 x 5000) x 0.75 = 33750.

### 3.2 Stolen branch
**Quirk:** the separate stolen calculation (CY:10750) repeats the suite discount at each level, omits
the genetech multiplier and omits nested drugs.

## 4. Gear
`Gear.TotalCost` (GE:4967), `CalculatedCost` (GE:4956), `OwnCostPreMultipliers` (GE:4926).

    unit(g)  = expr x (0.9 if discountedcost)
    total(g) = unit(g) x qty x M / costfor + qty x sum of total(child)

- `costfor` is how many units the price buys (10 rounds, say). It is not rounded up to whole packs.
- `qty` always multiplies the children. The parent's `costfor` does not divide them.
- M is the **direct** parent gear's `childcostmultiplier`, or 1 when there is no parent gear.
- Gear with a `parentid`, or added by an effect, is free only because its `cost` was saved as `0`.
  `addgear` effects marked full-cost keep the real price.

| Name | Value |
|---|---|
| `Parent Cost` | parent gear's `unit`; 0 if the parent is not gear |
| `Gear Cost` | the **parent** gear's unit x `qty` / `costfor` |
| `Children Cost` | sum over direct children of unit x `qty` / `costfor` |
| `Parent Rating` | rating of the parent gear, armor or ware |

Shipped uses: `Parent Cost` alone and times 2, 5, -0.5; `Gear Cost` times 0.2, 0.5; `Children Cost`
times 0.1. **Prices can be negative**, so do not clamp.

## 5. Weapons
`Weapon.OwnCost` (WE:6870), `TotalCost` (WE:6848).

    own(w)   = expr x (0.9 if discountedcost)      (0 when category is `Gear`)
    total(w) = own(w) + accessories + sum of total(underbarrel weapon)

- Underbarrel weapons are complete weapons, priced recursively.
- Weapons created by gear, ware, armor or a vehicle have `cost` `0`. The weapon's `included` flag is
  **not** a price rule.
- If the parent weapon lists the slot in `doubledcostweaponslots`, an underbarrel weapon there costs
  twice as much, and four times if both its mounts are listed.

Accessory (`WeaponAccessory.TotalCost` WA:2172, `OwnCost` WA:2217, expression WA:1387):

    own(a)   = 0 if `included`, else expr x (0.9 if discountedcost) x A x (2 per doubled slot)
    total(a) = own(a) + gear inside

- **Included accessories keep a real `cost` in the file.** Check the flag. Gear inside an included
  accessory is still charged.
- A = the sum of `accessorycostmultiplier` over equipped accessories where it is not 1, or 1 if none.
  **Quirk:** they add rather than multiply, and the accessory with the multiplier (Vintage, x2, the
  only shipped one) also multiplies itself.

| Name | Value |
|---|---|
| `Weapon Cost` | the weapon's own price, after its discount |
| `Weapon Total Cost` | that plus the other equipped accessories that are not included |
| `Weapon Rating` | the weapon's rating |

## 6. Armor
`Armor.TotalCost` (AR:2484), `OwnCost` (AR:2505), `ArmorMod.TotalCost` (AM:2189), `OwnCost` (AM:2239).

    own(armor)   = expr x (0.9 if discountedcost)
    total(armor) = own + sum of mods + sum of gear totals
    mod          = expr x (0.9 if discountedcost) + its own gear totals

- Mod variables: `Armor Cost` and `Parent Cost` = the armor's own price after its discount;
  `Armor Rating`; `Capacity` = the armor's capacity.
- Included mods and gear are free because `cost` was saved as `0`. An armor mod's `included` flag is
  **not** a price rule.

## 7. Vehicles, drones, drugs
`Vehicle.TotalCost` (VE:3170), `OwnCost` (VE:3237), `VehicleMod.TotalCost` (VM:2297), `OwnCost`
(VM:2309), `WeaponMount.TotalCost` (WM:1514), `OwnCost` (WM:1601).

    own(v)   = expr x (0.9 if discountedcost) x (0.9 if dealerconnection)
    total(v) = own + mods + weapon mounts + gear totals
    mod      = (0 if `included`, else expr x (0.9 if discountedcost)) + its weapons + its cyberware
    mount    = (0 if `included` or `freecost`,
                else expr x D + D x sum of options, with D = 0.9 if discountedcost)
               + its weapons + its mods

- The two vehicle discounts stack to 0.81. `dealerconnection` is saved (VE:1033). It is set at
  purchase, and on load if the field is missing, from `DealerConnection` effects matching the
  vehicle's category.
- **Included mods keep a real `cost` in the file.** Check the flag. Weapons and ware fitted to them
  are always charged, at the ware's own grade.
- Weapons directly under the vehicle (`vehicle/weapons`) are **not** added to its price.
- Mount options with `includedinparent` are free.
- Older "Gecko Tips" and "Gliding System" mods have their data refreshed on load (VM:535).

| Name | Value |
|---|---|
| `Rating` | the mod's effective rating |
| `Body` | total Body without this mod: base plus the bonuses of other equipped mods. **0 counts as 0.5** |
| `Handling`, `Speed`, `Acceleration`, `Sensor`, `Armor` | base values when written bare, total values in braces |
| `Vehicle Cost`, `Cost` | the vehicle's own price after discounts |
| `Parent Cost` | the same; for a mod in a weapon mount, the mount's own price |
| `Slots`, `Parent Slots` | slots of the item; of the mount |

**Quirk:** the sync stolen calculation charges the options of an included mount; the async one does
not.

Drugs (`Drug.Cost` DR:815, `TotalCost` DR:850): sum over components of the price at the chosen level
(or the saved `cost` when there are no components) x (0.9 if discounted) x `quantity`.

## 8. Lifestyles
`Lifestyle.CostPreSplit` (LS:4073), `GetTotalMonthlyCostAsync` (LS:4429), `TotalCost` (LS:3661).

### 8.1 Calculation
P(x) means 1 + x/100. "Product" runs over the qualities that apply at that step, using 0 for free
ones (8.3). Only qualities that are not built in take part.

1. t = `cost` x product of P(`basemultiplier`) over all qualities.
2. t = t x (1 + 0.1 x (`area` + `comforts` + `security`)), then add `area` x `costforarea` +
   `comforts` x `costforcomforts` + `security` x `costforsecurity`.
3. Entertainment qualities whose category contains "Asset": t x product of P(`multiplier`), then
   add their `cost`.
4. Every other quality except Entertainment and Contracts: the same, product first, then costs.
5. t = max(0, t x (1 + 0.1 x `roommates`)).
6. If `splitcostwithroommates` and `roommates` > 0: t / (`roommates` + 1). If the field is missing it
   is the opposite of `primarytenant`; if that is missing too, it is true when there are roommates.
7. Trust fund: if `trustfund` is set **and** the character's `TrustFund` level covers this base
   lifestyle, t = 0 and step 6 does not apply. Level 1 or 4 covers Medium, 2 Low, 3 High.
8. t = t x lifestyle effects (8.2).
9. Remaining Entertainment qualities (outings and services): t x product of P(`multiplier`), add
   their `cost`. If the product of their P(`basemultiplier`) is not 1, also add `cost` of the
   lifestyle x that product. **Quirk:** this adds the whole base again, not just the increase.
10. t = t x `percentage` / 100.
11. Add Contracts. They are monthly prices: for a `Day` increment divide by 4.34812 x 7, for `Week`
    by 4.34812. Percentages and effects never touch them.
12. total = t x `months`, which counts increments (days, weeks or months), not always months.

A trust fund therefore still pays for outings (9) and contracts (11).

### 8.2 Effects on the price
`LifestyleCost` effects apply if they name no lifestyle or name this base lifestyle.
`BasicLifestyleCost` effects apply too, but only when `type` is `Standard`.

    factor = P(sum from Dependents qualities)
           x P(sum from metatype, metavariant and heritage)
           x product of P(value) over all others

"Dependents" is recognised by the source quality's name containing `Dependent`. Effects with the
condition `once` apply to one lifestyle each: within a group sharing a unique key, the biggest
discount goes to the costliest lifestyle. **Quirk:** when ranking lifestyles, day prices are
converted with 4.34812 / 7 where x 7 looks intended.

### 8.3 Qualities that cost nothing
A quality contributes neither its price nor its percentages when any of these holds
(`LifestyleQuality.CostFree`, LQ:1721; LQ:2038, 2069):
- `free` is set;
- it is built in (`lifestylequalitysource` = `BuiltIn`), which includes free grids. Old files keep
  those in `freegrids/lifestylequality`; they load as built in;
- it is paid with lifestyle points: `uselpcost` is set, its type is Entertainment or Contracts, and
  its `allowed` list contains the base lifestyle or its equivalent. Old files call the field
  `contributetolimit`.

**Quirk:** the sync copy checks only `free` (LQ:1540). Use the async rule.

**Quirk:** the equivalents (Bolt Hole = Squatter, Traveler = Low, Commercial = Medium, Hospitalized =
High; LS:4672) are compared in capitals for the first three, while the saved names are not in
capitals, so only Hospitalized ever matches.

Quality prices are expressions (`5000 div 12`) and may be negative (Household Gremlins II, -1600).

### 8.4 Base prices
From `lifestyles.xml`, per month unless noted: Street 0, Squatter 500, Low 2000, Medium 5000,
High 10000, Luxury 100000, Commercial 8000, Bolt Hole 1000, Traveler 3000, Hospitalized Basic 500 a
day, Hospitalized Intensive 1000 a day. Street also charges 50 for each point of area, comforts and
security. The saved `cost` is what counts.

- The `type` values (Standard, Advanced, BoltHole, Safehouse) all use the same calculation. Type only
  decides whether `BasicLifestyleCost` applies, and Safehouse defaults to a `Week` increment.
- "Safehouse" also exists as a quality costing 500, an ordinary flat cost.

### 8.5 Load quirks
- **Quirk:** the area price is saved as `costforearea` but read as `costforarea`, so it is lost on
  reload.
- **Quirk:** some 2018 files carry `costforcomforts` or `costforsecurity` 50 on lifestyles other than
  Street. The repair on load does not clear them, because the data has no such field to copy, so they
  are still charged.

### 8.6 The older formula (2018 builds)
Needed only to reproduce `nuyen` in old files. From `Chummer/Backend/Equipment/Lifestyle.cs` at
`be687fa95` (2018-11-04), about lines 900-985; the same shape since `c0744f785` (2017-12-31).

    m     = [10 x (roommates + area + comforts + security) + lifestyle effects
             + sum of quality multipliers] / 100
    b     = whole part of (sum of basemultipliers / 100)
    t     = max(0, cost x max(1, m + b) + aspect costs + flat quality costs) x (1 + m)
    total = (t / (roommates + 1) unless primarytenant, x percentage / 100, + contracts) x months

Differences that change results:
- Percentages add up and also apply to flat quality costs. HEAD multiplies them one by one and adds
  the flat costs after them.
- `basemultiplier` is compared with 1 instead of being added to it, so a 20% base increase ("Extra
  Secure") costs nothing unless m + b exceeds 1. Three samples show this. That b is also cut to a
  whole number comes from reading only: the samples match either way.
- For the same reason m counts only through (1 + m), unless m + b exceeds 1 and it counts twice.
- An Entertainment or Contracts quality was free whenever `allowed` matched, whatever the points
  choice.

## 9. Reference summaries

### 9.1 What makes something free

| Marker | Effect on price |
|---|---|
| `cost` = `0` | the usual way parts that come with an item are free (ware, gear, armor mods, weapons) |
| `included` on a weapon accessory | own price 0; gear inside charged |
| `included` on a vehicle mod | own price 0; weapons and ware inside charged |
| `included` or `freecost` on a weapon mount | mount and options 0; contents charged |
| `includedinparent` on a mount option | 0 |
| `included` on a weapon or armor mod | none |
| `parentid` | none by itself |
| `capacity` = `[*]` on child ware | the child and its contents are skipped |
| weapon category `Gear` | own price 0; accessories charged |
| `stolen` | none, unless there is a Stolen allowance (1.2) |
| lifestyle quality free, built in or paid with points | 0 (8.3) |

`includedincapacity` does not appear in the code, the data or the samples.

### 9.2 Effects that change prices
The stacking rules for effect values are in `effects-sr5.md`.

| Effect | Acts on |
|---|---|
| `Nuyen`, `NuyenMaxBP` | the pool and its karma cap |
| `GenetechCostMultiplier` | own price of geneware; factor = 1 - sum of (1 - value/100) |
| `BlackMarketDiscount` | lets the buyer tick `discountedcost` for covered categories |
| `DealerConnection` | vehicles of the named categories, x0.9 |
| `LifestyleCost`, `BasicLifestyleCost` | lifestyles (8.2) |
| `TrustFund` | lifestyles (8.1 step 7) |

**No effect changes the nuyen price of cyberware or bioware in general.** `CyberwareEssCost`,
`BiowareEssCost` and `BasicBiowareEssCost` change Essence only.

### 9.3 Rounding
There is none. Totals keep full decimals and only the display rounds: one sample has a remainder of
756.333333333333. Whole-number values are the ones that are whole already (ratings, Body) or are
rounded when a rating bound is evaluated.

## 10. From reading only
No sample saved during creation exercises these, so they rest on the source alone:
- `discountedcost`, `suite`, `stolen`, schooling, `Nuyen` and genetech effects, dealer connection;
- `*` prices, gear `childcostmultiplier`, `accessorycostmultiplier`, doubled weapon slots;
- skipping `[*]` children (all saved ones have `cost` 0) and pricing a child by the root's grade when
  its own grade differs (none does);
- `Parent Cost` and `Children Cost` in gear, `Parent Cost` in ware, priced underbarrel weapons,
  priced weapons of category `Gear`, priced gear inside an included accessory;
- weapon mounts of any kind, their options and contents, priced weapons directly under a vehicle,
  Body bonuses from mods;
- priced drugs;
- roommates, trust funds, Day and Week increments, `once` effects;
- all of 8.1 where it differs from 8.6.

## 11. Results against the samples
All 27 files in `Chummer.Tests/TestFiles` with `created` = False, saved by builds 5.183.0 to 5.202.58.
"Left" is the computed remainder. Both columns use the same rules for the pool and every item; only
the lifestyle formula differs. A match means equal to within 1e-9.

| Sample | Saved by | Pool | Saved `nuyen` | Left, HEAD | Difference | Left, 2018 lifestyles | Difference |
|---|---|---|---|---|---|---|---|
| Apex Predator | 5.202.24 | 100000 | 0 | 4.5 | 4.5 | 0 | match |
| BLUE | 5.202.0 | 468000 | 756.3333 | -243.6667 | -1000 | 756.3333 | match |
| Barrett | 5.202.29 | 470000 | 617.5 | 617.5 | match | 617.5 | match |
| Bastion | 5.202.29 | 470000 | 0 | 15 | 15 | 0 | match |
| Blindfire | 5.202.24 | 454000 | 300 | 300 | match | 300 | match |
| Davis Jones | 5.183.0 | 26000 | 35 | 35 | match | 35 | match |
| Fuzzy-chargen | 5.202.37 | 275000 | 610 | 610 | match | 610 | match |
| Gangerbean | 5.202.24 | 140000 | 20 | -460 | -480 | 20 | match |
| Gentle Earthquake | 5.202.53 | 160000 | 90 | 315 | 225 | 90 | match |
| Ghile Mear | 5.202.10 | 462000 | 13780 | 13780 | match | 13780 | match |
| Harmony | 5.202.0 | 26000 | 794 | 794 | match | 794 | match |
| Miko | 5.202.44 | 26000 | 250 | 250 | match | 250 | match |
| Mittens Chargen | 5.202.33 | 285000 | 2130 | 2290 | 160 | 2130 | match |
| Monomax (approved) 3 | 5.202.0 | 140000 | 64 | 8 | -56 | 64 | match |
| Munin | 5.202.58 | 26000 | 550 | 550 | match | 550 | match |
| Ocelot2.0 | 5.202.29 | 6000 | 90 | 119 | 29 | 90 | match |
| Popstar | 5.202.0 | 70000 | 1203 | 1223 | 20 | 1203 | match |
| Rez0luti0n2.0 | 5.202.35 | 26000 | 400 | 499.2 | 99.2 | 400 | match |
| SCSi | 5.202.0 | 450000 | 55 | 55 | match | 55 | match |
| Skink | 5.202.24 | 6000 | 0 | 110 | 110 | 0 | match |
| Soma | 5.202.0 | 12000 | 5 | 5 | match | 5 | match |
| Spirit_Warden | 5.202.51 | 26000 | 10 | 10 | match | 10 | match |
| Tenshi | 5.202.36 | 26000 | 120 | 120 | match | 120 | match |
| Ushi Resub | 5.202.28 | 8000 | 50 | 50 | match | 50 | match |
| Yeti-#ffffff2 | 5.202.55 | 6000 | 1145 | 1161 | 16 | 1145 | match |
| prime | 5.202.58 | 200000 | 10000 | 10000 | match | 10000 | match |
| resub | 5.202.58 | 16000 | 195 | 195 | match | 195 | match |

**15 of 27 match with the current lifestyle formula, 27 of 27 with the 2018 one.**

- The differences in the HEAD column lie entirely in the lifestyle total, since nothing else changes
  between the columns. They are version drift, explained by the formula in 8.6, not errors in the
  item rules.
- Unexplained mismatches: none.
- The files cannot show that HEAD's own lifestyle formula is described correctly. A character saved
  by a current build, or a run of Chummer, would be needed. In all the samples that match
  both ways the two formulas give the same total.
- The pool cap was taken from each file's own `nuyenmaxbp` (10, or 25 for the two Prime Runner files).
