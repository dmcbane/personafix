# SR4 cost of belongings during creation: behaviour spec (ChummerGenSR4)

Behaviour description for an independent implementation: how Chummer prices each item and totals them. **Quirk** marks behaviour that looks unintended; decide deliberately whether to copy it. "UNCONFIRMED" marks what was read or inferred but not verified. Section 8 says what real saves confirm. Citations are `Class.member (file:line)` under `vendor/ChummerGenSR4/Chummer/`; `eq` stands for `clsEquipment.cs`. The save format in general is in [creation-sr4.md](creation-sr4.md) section 3.

## 1. Balance

```
available = nuyenbp x nuyen per point + sum of Nuyen improvements
spent     = total of every item in
            cyberwares/cyberware, armors/armor, weapons/weapon,
            gears/gear, lifestyles/lifestyle, vehicles/vehicle
leftover  = available - spent
```
`frmCreate.CalculateNuyen (frmCreate.cs:16823)`

- Nuyen per point is 5,000 (BP) or 2,500 (Karma). Both are settings: `nuyenperbp` and `karmacost/karmanuyenper` (clsOptions.cs:787, 829).
- The lists are the top-level ones only. Nested items are reached through their parents. Bioware sits in `cyberwares` with `improvementsource` = `Bioware`.
- Leftover may be negative. It blocks only the career gate.

### 1.1 The saved root `nuyen`
- It is the **career balance**, and creation never reads it. Leftover is not saved anywhere: recompute it. `Character.Save (clsCharacter.cs:324)`, `Character.Load (clsCharacter.cs:974)`
- All 261 sample saves with `created` = False hold 0, whatever was bought.
- **Ignore it whenever `created` is False.** It could be stale: refusing the "extra Karma" warning cancels finalising, but the starting-nuyen step still runs and sets it. `frmCreate.ValidateCharacter (frmCreate.cs:20134-20189)`. No sample save shows this.
- On entering career mode it becomes the starting nuyen (creation-sr4.md section 4). After that, purchases and income change it. Item costs then no longer explain it.

## 2. Conventions

### 2.1 Rounding operations
| Name here | Meaning |
|---|---|
| `even(x)` | Nearest integer, exact halves to the even neighbour (4.5 to 4, 13.5 to 14) |
| `up(x)` | Ceiling |
| `idiv(a, b)` | Integer division, truncating toward zero |
| `whole(x)` | The value must already be whole. If not, Chummer hits a number-format error rather than rounding |

Totals are 32-bit integers. Multipliers are doubles, and the order given matters where noted.

### 2.2 The discount
`disc(x)` = `even(x * 0.9)` if the item's `discountedcost` is True **and the character is not created**, otherwise x.

- It is the Black Market Pipeline discount, ticked per item. All of the item types here have it except lifestyles.
- It covers only the item's own price. Children, plugins and mounted items need their own tick.
- Prices derived from a parent (`Weapon Cost`, `Armor Cost`, `Vehicle Cost`, `Gear Cost`, `*N`) use the parent's **undiscounted** price.
- After creation the flag reads as False, and is saved as False.
- **Quirk:** pricing never checks that the character still has the quality. Losing it only hides the tick box, so ticked items stay discounted. `frmCreate.objCharacter_BlackMarketChanged (frmCreate.cs:1740)`

### 2.3 Cost text
`cost` is text, kept as it was in the data and evaluated each time. Armor, weapons and lifestyles store a plain integer instead.

| Form | Where |
|---|---|
| Integer (may carry a `+` sign, e.g. `+400`) | everywhere |
| Arithmetic with `Rating` | ware, gear, armor mods, vehicle mods, weapon mods |
| `FixedValues(a,b,c)`: entry number `rating`, counting from 1 | ware only |
| `*N`: a surcharge on the parent | ware children only |
| `Gear Cost` | gear children |
| `Armor Cost` | armor mods |
| `Weapon Cost` | weapon mods, accessories (accessories: that exact text only) |
| `Total Cost * N` (N an integer) | weapon mods |
| `Vehicle Cost`, `Body`, `Speed`, `Accel(Running)`, `Accel` | vehicle mods |

- Expressions use XPath arithmetic: `+ - *`, `div`, parentheses, decimals such as `.25`. The variable names are replaced by numbers first.
- **`Parent Cost`, `Parent Gear Cost` and `stolen` do not exist in this version.** Neither the code nor the data has them.
- `Variable(min-max)` and `Variable(min+)` are resolved when the item is added: the player types a price, which replaces the text.

### 2.4 Prices fixed when the item is added
Price from the **saved** `cost`, never from the catalogue, because these choices overwrite it:

| Choice | Saved result |
|---|---|
| Variable price | The number typed |
| Used vehicle | `up(price x (1 - discount%))`. `frmSelectVehicle.AcceptForm (frmSelectVehicle.cs:401)` |
| Do It Yourself (Commlink Upgrade category only) | `cost` x 0.5, as decimal text. `frmCreate.PickGear (frmCreate.cs:18194)` |
| Hacked program | Each non-empty tier becomes `(old text) * 0.1` (frmCreate.cs:18199-18205) |
| "Free" tick | `cost` = 0, and all tiers for gear. The tick is mostly hidden during creation. |
| Stacked focus | One new gear item priced at the sum of the merged foci's totals (frmCreate.cs:8335-8364) |
| Nexus | One gear item with a computed price; its component children cost 0. `frmSelectNexus.CalculateNexus (frmSelectNexus.cs:105)` |
| Removing the Obsolete mod | Adds a `Retrofit` mod priced `even(vehicle price x typed% / 100)` (frmCreate.cs:6722) |
| Advanced lifestyle | Section 7.2 |

- **Quirk:** halving an odd price gives text such as `12.5`. The plain-integer path cannot read it, so pricing should fail. UNCONFIRMED at runtime.
- **Quirk:** a Nexus with Response above 6 is charged nothing for Response; the formula multiplies a zero by mistake.

## 3. Cyberware and bioware
`Cyberware.TotalCost (eq:3744)`, `Cyberware.TotalCostWithoutModifiers (eq:3862)`

**Own price, before discount:**
```
raw  = whole(expression)    if cost contains "Rating"
       chosen entry         if FixedValues
       integer              otherwise; unreadable text counts as 0
base = even(raw * grade multiplier)
```

| Grade (`grade`) | Multiplier |
|---|---|
| Standard | 1 |
| Standard (Second-Hand) | 0.5 |
| Alphaware | 2 |
| Alphaware (Second-Hand) | 1 |
| Betaware | 4 |
| Deltaware | 10 |

Every cyberware grade also has a variant with ` (Adapsin)` added to its name, at the same multiplier. Read the figures from the `grades` section of `cyberware.xml` and `bioware.xml`. An unknown grade counts as Standard.

**Total of a top-level piece:**
```
sub = disc(base)
for each direct child in children/cyberware:
    if child.capacity is not "[*]":
        if child.cost starts with "*N":  sub += child.disc(even(base * (N - 1)))
        else:                            sub += child.disc(child.base)
    sub += total of each gear in child.gears          (even when capacity is "[*]")
sub += total of each gear in this piece's gears
total = even(round2(sub * M * S))
```
- `round2` rounds to 2 decimals, halves away from zero.
- S = 0.9 if this piece's `suite` is True, otherwise 1.
- M is the genetech multiplier (section 3.1), otherwise 1.

Points that are easy to get wrong:
- **A child uses its own saved `grade`.** The editor sets children to the parent's grade when the parent's is changed, but the price reads each one separately. `frmCreate.cboCyberwareGrade_SelectedIndexChanged (frmCreate.cs:12385)`
- **`capacity` = `[*]` means a built-in subsystem: its price is ignored**, though it often has one. As a top-level item it is charged normally.
- `*N` uses the parent's price after grade. `*1.1` therefore adds 10% of the graded parent price. The child's own grade is ignored. As a top-level item, `*N` is unreadable and costs 0.
- S and M cover the **whole** subtotal: children and gear too. A child's own `suite` flag is ignored. A suite marks every piece it creates. `frmCreate.CreateSuiteCyberware (frmCreate.cs:20246)`
- **Quirk:** a suite's 10% therefore also applies to anything the player later plugs into it.
- **Quirk: only one level of children is priced.** Children of children are free, and so is their gear.
- **Quirk:** on load, a bioware grade is looked up in the *cyberware* list, because the source is read afterwards. The shipped lists agree, so prices do not change. `Cyberware.Load (eq:2656)`
- A FixedValues item with rating 0 has no entry and fails.

### 3.1 Genetech multiplier
Only for bioware. M starts at 1.

| Improvement type | Applies when `category` | Effect |
|---|---|---|
| `GenetechCostMultiplier` | starts with `Genetech` | M -= 1 - `val`/100, for each enabled one |
| `TransgenicsBiowareCost` | is exactly `Genetech: Transgenics` | the same, on top |

- Shipped sources: Genecrafted (80) and Genetic Heritage (80). One gives 0.8. Both on a transgenic give 0.6, not 0.64.
- If M comes to exactly 0 it is reset to 1.
- Only the top-level piece's category is tested.
- **Quirk:** the test for whether to apply uses the normal stacking rules, but the reduction then adds up every enabled improvement, ignoring them.

## 4. Gear
`Gear.TotalCost (eq:11515)`, `Gear.CalculatedCost (eq:11440)`

**Which text:** `cost` if it is not empty. Otherwise by rating: up to 3 `cost3`, up to 6 `cost6`, above that `cost10`. Most programs and autosofts use tiers. The rating multiplies the whole price, so Rating 4 at `Rating * 1000` is 4,000.

**Unit price** (the first matching row wins; the test looks at all four fields, whichever is used):

| Any field contains | Unit price |
|---|---|
| `Gear Cost` | `whole(expression)` with `Gear Cost` = the parent's `calc` below. 0 with no parent. `Rating` is not replaced here. |
| `Rating` or `*` | `up(expression)` |
| neither | `cost` as an integer; empty is 0, and tiers are **not** consulted |

**Total:**
```
kids  = sum of child totals (children/gear, recursive)
total = idiv(disc(unit) * qty * parentMult, costfor) + kids * qty
calc  = idiv(unit * qty, costfor)                    no discount, children or parentMult
```
- `costfor` is saved only when above 1; missing means 1. It is the number of units the price buys. Ammunition at 50 per 10, `qty` 100, costs 500.
- `parentMult` is the parent's `childcostmultiplier` (missing = 1). It affects direct children only. It ships on one item, "Spare Clip (HK Urban Fighter)", at 2.
- **The parent's `qty` always multiplies its children**, at every level, and is not divided by `costfor`. **Quirk:** 10 rounds with `costfor` 10 and a 5 nuyen plugin cost price + 50.
- Gear inside ware, armor, an accessory or a vehicle counts as having no parent: no `parentMult`, and a `Gear Cost` item there costs 0.
- **Quirk:** `Gear Cost` already includes the parent's `qty`, and that `qty` then multiplies the child again. One shipped item uses it: Unrestricted Agent, `Gear Cost * 0.2`.
- **Quirk:** `calc` does not treat `*` as an expression. A parent priced `(500) * 0.1` can be priced itself, but not used for `Gear Cost`.
- **Quirk:** copied gear forgets who its children's parents are until the save is reloaded, so `Gear Cost` and `parentMult` lapse meanwhile. `Gear.Copy (eq:9980)`
- Commlinks and operating systems follow the same rules.
- Bonding a focus costs points, not nuyen.

## 5. Weapons
`Weapon.TotalCost (eq:6061)`

Let B = the weapon's `cost`, and V = the vintage multiplier below.

```
total = disc(B)
      + each weaponmod with included = False:   its price
      + each accessory with included = False:   its price + its gear totals
      - B, if category starts with "Cyberware" or is "Gear"
      + total of every underbarrel/weapon       (recursive)
```

| Part | Price |
|---|---|
| Accessory `WeaponAccessory.TotalCost (eq:7808)` | disc(B x V) if the text is `Weapon Cost`, otherwise disc(integer x V) |
| Mod, ordinary `WeaponMod.TotalCost (eq:8745)` | disc(whole(expression) x V), with `Weapon Cost` = B |
| Mod, `Total Cost * N` | disc(T x N), where T = B + the prices of all non-included mods that are not `Total Cost` ones |

- T uses the undiscounted B but the discounted mod prices. Accessories are not in it. `Weapon.MultipliableCost (eq:6037)`
- **V** is the `accessorycostmultiplier` of the last mod where it or `modcostmultiplier` exceeds 1, otherwise 1. Both fields are saved only when not 1. The one shipped source is Vintage (2 and 2, price 0). `Weapon.CostMultiplier (eq:7188)`
  - It is applied even if that mod is `included` or not installed.
  - It does not touch B, gear on accessories, or a `Total Cost` mod directly.
  - **Quirk:** the accessory multiplier is used for mods too; `modcostmultiplier` is only tested.
- **Weapons made by gear or ware** are separate entries in the character's `weapons`, with categories starting `Cyberware` or equal to `Gear`. B is subtracted because the parent item was charged for it. Only their added parts cost anything. Weapons granted by qualities have price 0.
- **Quirk:** ticking the discount on such a weapon gives disc(B) - B, a refund of 10%.
- **Underbarrel weapons are charged even when `included` is True.** Built-in ones are free only because the data prices them at 0.
- `installed` has no effect on price.

## 6. Armor and vehicles

### 6.1 Armor
`Armor.TotalCost (eq:1700)`, `ArmorMod.TotalCost (eq:852)`

Total = disc(`cost`) + every `armormods/armormod` price + every `gears/gear` total.

| Mod text contains | Mod price |
|---|---|
| `Armor Cost` | disc(up(expression)) with the armor's undiscounted `cost`. `Rating` is not replaced. |
| `Rating` | disc(up(expression)) |
| neither | disc(integer) |

- The two `up` cases round the double to 15 significant digits first, so floating-point dust does not add 1. Gear's `up` does not; no shipped price is affected.
- **`included` and `includedinparent` are ignored by the price.** Built-in mods and gear are free because their `cost` is stored as 0 when the armor is created. `Armor.Create (eq:944)`
- **Quirk:** so ticking "included" on an armor mod by hand does not make it free, unlike on a weapon.

### 6.2 Vehicles
`Vehicle.TotalCost (eq:15617)`, `VehicleMod.TotalCost (eq:14202)`

```
total = disc(cost)
      + each mods/mod with included = False:  disc(even(expression))
      + each mods/mod, included or not:       totals of its weapons/weapon and cyberwares/cyberware
      + each gears/gear total
```

| Variable | Value |
|---|---|
| `Rating` | the mod's `rating` |
| `Vehicle Cost` | the vehicle's undiscounted `cost` |
| `Body` | the vehicle's `body`; **2 if it is 0** (microdrones) |
| `Speed` | the vehicle's `speed` |
| `Accel(Running)`, `Accel` | second and first number of `accel` ("10/25"). Replace `Accel(Running)` first. |

- These are base statistics, before mods.
- **Weapons in `vehicle/weapons` are never charged.** They are ones made by gear or ware in the vehicle. **Quirk:** accessories and mods added to them are free too.
- A weapon built into the vehicle has its `cost` stored as 0, as does built-in gear. **Quirk:** parts the player adds to such a weapon using `Weapon Cost` are therefore free.
- Mounted weapons and ware follow sections 3 and 5 in full.
- `installed` has no effect on price.
- **Quirk:** the price shown for a single mod demands a whole number, unlike the total. Off-Road Suspension (`Vehicle Cost * .25`) can fail there. Display only. `VehicleMod.OwnCost (eq:14249)`

## 7. Lifestyles

### 7.1 Total
`Lifestyle.TotalMonthlyCost (eq:9449)`, `Lifestyle.TotalCost (eq:9438)`

```
modifier = LifestyleCost improvements + (BasicLifestyleCost improvements, if type is Standard)
monthly  = even(cost * (1 + modifier / 100) * (1 + 0.1 * roommates) * (percentage / 100))
total    = monthly * months
```
- Use doubles, in that order. In a trial of 4,400 combinations (four prices, 0 to 10 roommates, 1 to 100%), exact arithmetic gave a different answer in 31 cases at a half.
- Rounding happens per month, then `months` multiplies.
- Missing fields: `roommates` 0, `percentage` 100, `type` Standard. `type` is `Standard`, `BoltHole`, `Safehouse` or `Advanced`.
- For a Safehouse the price is per week, so `months` counts weeks.
- Limits in the dialog: roommates 0 to 10, percentage up to 900, months at least 1.
- `purchased`, `qualities` and the five aspect fields do not affect the total.
- `cost` is stored before roommates, percentage and modifiers.

| Standard lifestyle | Per month |
|---|---|
| Street | 0 |
| Squatter | 500 |
| Low | 2,000 |
| Middle | 5,000 |
| High | 10,000 |
| Full Immersion | 30,000 |
| Luxury | 100,000 |
| Cyberzombie Lifestyle Addition | 2,000 |

### 7.2 Advanced price
Worked out in the dialog and stored in `cost`. `frmSelectAdvancedLifestyle.CalculateValues (frmSelectAdvancedLifestyle.cs:521)`

1. LP = the `lp` of the five aspects (`comforts`, `entertainment`, `necessities`, `neighborhood`, `security`) + the `lp` of each chosen quality (negative ones are negative). At least 0.
2. For BoltHole and Safehouse, an aspect's `slp` is used instead of `lp` if it has one.
3. LP 0 to 28: look up `costs` in `lifestyles.xml` (`safehousecosts` for a Safehouse).
4. LP 29 or more: the 30 row + (LP - 30) x the `31+` row. The step is 25,000, or 35,000 for a Safehouse.

**Quirk:** LP 29 has a table row that is never used. It comes out at 75,000 for both types, not 90,000 or 95,000, which is less than LP 28 costs (80,000 or 85,000).

## 8. Summary tables

### 8.1 What costs nothing
| Item | Rule |
|---|---|
| Weapon accessory, `included` True | Skipped, **with any gear on it** |
| Weapon mod, `included` True | Skipped |
| Vehicle mod, `included` True | Own price skipped; its weapons and ware still charged |
| Armor mod `included`, gear `includedinparent` | Flag ignored; free because `cost` is 0 |
| Underbarrel weapon, `included` True | Flag ignored; free because `cost` is 0 |
| Ware child with `capacity` `[*]` | Price skipped, its gear charged |
| Ware grandchildren | Never priced |
| Weapons directly on a vehicle | Never priced |
| Program plugins added automatically (Copy Protection, Registration and similar) | `cost` stored as 0 |
| Gear that comes with other gear | `cost` stored as 0 |

`equipped` and `installed` never matter.

### 8.2 Improvements that change prices
| `improvementttype` | Effect | Shipped sources |
|---|---|---|
| `Nuyen` | Adds `val` to available nuyen | In Debt (5,000 to 30,000) |
| `NuyenMaxBP` | Raises the points cap, not prices | Born Rich (60) |
| `LifestyleCost` | Percentage on every lifestyle | Centaur, Naga, Pixie, Sasquatch +50; Ogre Stomach -20; Beak, Photometabolism -10; Free Spirit (critter data) -10; four bioware items at +10 or -10 |
| `BasicLifestyleCost` | Percentage on Standard lifestyles | Free Spirit (metatype data) -10 |
| `GenetechCostMultiplier`, `TransgenicsBiowareCost` | Section 3.1 | Genecrafted; Genetic Heritage |
| `BlackMarketDiscount` | Shows the discount boxes | Black Market Pipeline; Dry Addict (all four) |

- Values combine by the general stacking rules (effects-sr4.md section 1.3), except the reductions in 3.1.
- The Restricted and Forbidden price multipliers in the settings file (`multiplyrestrictedcost` and related) are used **only in career mode**. Ignore them in creation.

### 8.3 Where rounding happens
| Place | Operation |
|---|---|
| Any discount | `even`, per item, before children are added |
| Ware: grade; `*N` surcharge | `even` |
| Ware: suite and genetech, on the whole subtotal | 2 decimals half away from zero, then `even` |
| Ware and weapon mod expressions; `Gear Cost` | none; must be whole |
| Gear `Rating` or `*`; armor mod expressions | `up`, per unit, before the discount |
| Gear `qty` / `costfor` | `idiv`, after multiplying; children excluded |
| Vehicle mod expression | `even` |
| Lifestyle | `even` once per month |
| Used vehicle | `up`, once, when added |

## 9. Verification

No save holds a leftover or a per-item total, and none of the created saves logs a career purchase. But 133 created saves hold a "Starting Nuyen" expense, which depends on the leftover. All 133 have the Street lifestyle (1 die, x 10), so:

```
starting nuyen = max(0, (dice + min(3, floor(leftover / 100))) * 10)
```
The dice total is typed by the player, and the box opens at its minimum of 1. **The comparison assumes it was left at 1.** Under that assumption each entry says which range the leftover was in. A script applied sections 1 to 7 to all 398 saves; every one could be priced.

### 9.1 Starting nuyen: 133 of 133 match
| Saved | Implies leftover | Matches | How strong |
|---|---|---|---|
| 10, 20, 30 | One 100-nuyen window | 15 | 5 have purchases (below). The other 10 bought nothing. |
| 40 | 300 or more | 60 | One-sided |
| 0 | Below 0 | 58 | Weak: all have purchases and no nuyen points |

| Save | Available | Spent | Leftover | Saved |
|---|---|---|---|---|
| Mitsuhama Handlers | 60,000 | 59,920 | 80 | 10 |
| Three-Two | 30,000 | 29,880 | 120 | 20 |
| Tokyo Metro Heiken Security Officers | 5,000 | 4,890 | 110 | 20 |
| Tokyo Metro Saino Security Officers | 45,000 | 44,720 | 280 | 30 |
| Warform Cheetahs | 90,000 | 90,000 | 0 | 10 |

### 9.2 Supporting evidence: leftover under one point
Someone buying just enough points ends with a leftover of at least 0 and less than one point (5,000 or 2,500). This is an assumption about the authors, not a Chummer rule. Of the 86 saves with nuyen points, **81 fit**, including all 65 created ones.

### 9.3 Which rules the saves test
Each rule was switched off alone. "Broken" counts starting-nuyen entries that then stop matching (from 0). "Outside" counts saves outside the 9.2 range (from 5).

| Rule switched off | Broken | Outside |
|---|---|---|
| Divide by `costfor` | 16 | 34 |
| `[*]` subsystems are free | 12 | 22 |
| `included` weapon mods are free | 8 | 14 |
| Ware children are charged | 3 | 29 |
| Gear or ware weapons not charged twice | 3 | 10 |
| Accessories are charged | 2 | 11 |
| Gear children are charged | 1 | 31 |
| Armor mods are charged | 1 | 13 |
| `included` accessories are free | 1 | 8 |
| `included` vehicle mods are free | 1 | 7 |
| Grade multiplier | 0 | 16 |
| Gear inside ware is charged | 0 | 11 |
| `Weapon Cost` | 0 | 8 |
| Grade on ware children | 0 | 7 |
| Lifestyle months | 0 | 7 |
| Suite 10%; ware grandchildren free; `*N` surcharge; `Nuyen` improvement | 0 each | 6 each |

The last row rests on one save each: Troll Samurai for the first two, Bacchus, and Dwarf Samurai.

### 9.4 Unexplained
Five `examples` archetypes (all `created` False) have more left than one point:

| Save | Available | Spent | Leftover |
|---|---|---|---|
| Drone Rigger | 250,000 | 155,900 | 94,100 |
| Smuggler | 250,000 | 224,025 | 25,975 |
| Street Samurai | 195,000 | 175,250 | 19,750 |
| Hacker | 150,000 | 135,950 | 14,050 |
| Sprawl Ganger | 30,000 | 24,100 | 5,900 |

None of the changes in 9.3 brings any of them into range. The money may simply be unspent, but that is UNCONFIRMED. The other 11 archetypes fit.

### 9.5 Not tested by any save
These rest on reading the code alone:
- The discount (never True in a save), second-hand grades, genetech multipliers, `Gear Cost`, `childcostmultiplier`.
- Vintage, `Total Cost` mods, `Armor Cost`, `Vehicle Cost`.
- Roommates, percentage, advanced lifestyles. `LifestyleCost` appears in three saves, all on Street at 0.
- Underbarrel weapons with a price, and weapons directly on a vehicle.
- Used vehicles, Do It Yourself, hacked programs, Nexus, Retrofit.
- All half-way rounding.

These occur in saves, but dropping the rule breaks nothing, so they are **not confirmed**: a parent's `qty` multiplying its children (6 saves affected), gear on armor (4), gear on accessories (5), and charged vehicle mods (3). Gear on vehicles only appears at price 0.
