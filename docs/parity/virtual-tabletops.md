# Virtual tabletops: what each edition has, and what it reads

Looked up on 2026-12-28 in the public repositories of the systems and sheets. Formats were
learned from their importers; personafix writes them with code of its own.

| Repository | Commit |
|---|---|
| Shadowrun4-FoundryVTT | `cda5292e8a4e` |
| fvtt-sr4-chummer-import | `a63f6f0d2fae` |
| SR5-FoundryVTT | `37be0dee9608` |
| foundry-shadowrun6-eden | `9aacb5e1a072` |
| roll20-character-sheets | `68c051fd232c` |

## Targets

| Edition | Where | Name | Licence | How a character gets in |
|---|---|---|---|---|
| SR4 | FoundryVTT 14 | `shadowrun4e` 1.32.0 (Tarislowatsch) | MIT | the module `sr4-chummer-import` (MIT) reads the character XML that Chummer prints |
| SR5 | FoundryVTT 14 | `shadowrun5e` 0.38.0 (SR5-FoundryVTT) | GPL-3 | built-in import of the JSON that Chummer 5a exports |
| SR6 | FoundryVTT 13–14 | `shadowrun6-eden` 4.0.11 (yjeroen) | GPL-3 | Foundry's own "Import Data" on an actor of the type `Player` |
| SR4 | Roll20 | `Shadowrun4thEdition` | MIT | no import: **no usable target** |
| SR5 | Roll20 | `Shadowrun5thEdition` (Levett), `Shadowrun5th` (xyro) | MIT | both read Chummer 5a's exported JSON, pasted into the sheet |
| SR5 | Roll20 | `Shadowrun5e`, `Shadowrun5e-Gerdofal`, `Shadowrun5D-german` | MIT | no import found: **no usable target** |
| SR6 | Roll20 | `Shadowrun Sixth World` (Culp), `Shadowrun6th-German` | MIT | both read the JSON of the character program Genesis, pasted into the sheet |

Roll20 has no import of its own for a sheet; what is pasted is read by the sheet. The licence of
the Roll20 sheets is that of their common repository.

## So four files are enough

1. **SR5, Chummer's exported JSON** (done, `crates/import-export/src/tabletop/sr5.rs`): one file
   for Foundry and for both Roll20 sheets.
   This is not the `.chum5` file that personafix writes already: it is Chummer's *printed*
   character, with totals, dice pools and English names (`name_english`, `total`, …).
2. **SR4, Chummer's printed XML** (done, `crates/import-export/src/tabletop/sr4.rs`): for the Foundry module. The `.chum` file does not do, as it
   has no `base` and `total` for the attributes.
3. **SR6, an actor for Foundry** (done, `crates/import-export/src/tabletop/eden.rs`): an actor document of the type `Player` with its items.
4. **SR6, Genesis JSON** (done, `crates/import-export/src/tabletop/genesis.rs`): for the two Roll20
   sheets, but once for each, as one reads English words and the other German ones.

## SR5: what arrives

Tested with Chummer's own 34 test characters: `tools/tabletop/roll20.mjs` runs the two sheets'
importers outside of Roll20, and the attributes, Essence, dice pools, qualities and contacts they
end up with are compared with the character. `tools/tabletop/foundry.mjs` compares the files with
the type that Foundry's importer declares. Both need copies of the repositories in `vendor/vtt/`,
which aren't part of this one. **Nobody has opened such a file in FoundryVTT or on Roll20 itself
yet.**

| | FoundryVTT `shadowrun5e` | Roll20 `Shadowrun5thEdition` | Roll20 `Shadowrun5th` |
|---|---|---|---|
| Attributes, skills, qualities, contacts | yes | yes | yes |
| Weapons, armor, gear, vehicles, drones | yes | yes | yes |
| Weapons mounted on vehicles | yes | no | one for each mount |
| Spells, powers, complex forms | yes | yes | yes |
| Martial arts | no | yes | yes |
| Metamagics, echoes, critter powers | yes | no | yes |
| Essence | 6 less what the augmentations took | the total | 6 less what the augmentations took |
| Damage taken | no | no | no |
| Spirits, sprites, bonuses for certain situations | not in the file | not in the file | not in the file |

Things that are easy to get wrong:

- A list of one entry is that entry, an empty one is `null`. A sheet reads a missing one as an error.
- `Shadowrun5th` finds Body and Willpower by their place, takes whoever has a line for Resonance for a
  technomancer, and mixes up an active and a knowledge skill of one name: the active one goes last.
- Only gear has a quantity: Foundry counts the price of parts twice in anything else that has one.
- Programs stand beside the device: `Shadowrun5th` would find them in both places.
- Foundry finds the second attribute against drain only in the list `drainattribute`, beside
  "willpower"; the sheets read `drainattributes`.
- Mounted weapons belong to their mount, and accessories need a `mount`, augmentations inside others
  a `capacity`, or Foundry drops them.
- Weapons have their numbers with and without the loaded ammunition, as Foundry adds it again. It
  takes the armor of modifications off the total for the same reason, and what a grade does to price,
  availability and Essence.

## SR6 on Roll20: what arrives

Tested like SR5 with characters of ten kinds and two who own and know everything in the books. The
test also tells the sheets of every change, as Roll20 does, since they work out some values anew.
Both importers run through without an error. Attributes, the dice pools of skills and weapons and
the Defense Rating match, or a note at the export names the difference; and the name of each thing
owned is somewhere on the sheet, or a note names its kind. Nobody has pasted such a file on Roll20
itself yet.

| | `Shadowrun Sixth World` | `Shadowrun6th-German` |
|---|---|---|
| Attributes, skills, qualities, contacts, SINs | yes | yes |
| Weapons | yes; the sheet works out the pool | yes, without what is fitted to them |
| Armor, gear, augmentations | yes | yes; ratings and contents only in the name or description |
| Vehicles | yes, their weapons by name | as drones, the same |
| Spells, adept powers | yes | yes |
| Rituals, complex forms, metamagics, echoes, martial arts | yes | no |
| Devices for the Matrix | yes, with programs | by name, among the gear |
| Essence | 6 less what the augmentations took | not taken |
| Nuyen, street name, notes, Heat, Reputation | yes | no |
| Favors of contacts | yes | no |
| Tradition, mentor spirit, spirits, sprites, damage | not in the file | not in the file |

Things that are easy to get wrong:

- The German sheet finds the attributes by their place, and takes the first and the last sign of a
  weapon's damage: given a list it takes the first and last entry, so that 12 stays 12.
- It reads a drone's handling from the *vehicle* in the same place, and stops if there is none.
- It has no German word for Charisma, and enters Agility for the two skills that need it.
- The English sheet ignores a weapon's pool: Agility and the skill (−1 without it), and a die more
  if a part has "smartgun" in its name. So the file only has that part if the die counts.
- It looks for "(2 FP)" in a contact's name for favors, and stops at any other "FP", as in a police
  force's name. So every name has the brackets.
- Empty notes become the word "undefined"; one space doesn't.
- The German sheet spells Resonance "Resonanze", knows no skill rating below 1, and takes a thing's
  page for its description.
- A license or a lifestyle that names an unknown SIN stops the import; two SINs of one name are one.

## SR6 on FoundryVTT: what arrives

`tools/tabletop/eden.mjs` loads the system's own code without FoundryVTT and lets it work out the
same characters as above. Attributes, Essence, skills, monitors, Initiative, Attack and Defense
Ratings, the tests with attributes, drain and fading, and each weapon's pool, ratings and damage
come out as here, and all that is owned is there by name. Nobody has opened such a file in
FoundryVTT itself yet.

Not in the file: spirits, sprites and scores with single factions. Street name, stream and mentor
spirit have no fields there and stand in the notes. Weapons of vehicles and programs are only named
with their vehicle or device. A vehicle is a thing of the character, not an actor of its own.

Things that are easy to get wrong:

- The system works out every total itself. So the file has the character's own values, and the
  difference goes into the modifier beside each; it adds no more than 4 to an attribute or skill,
  so what is above that counts as the character's own.
- It adds Strength, or Reaction for whips, to a weapon's rating at close range.
- It takes Essence off for each augmentation; what else has been lost is in the starting value.
- After the import it takes the persona's Attack, Sleaze, Data Processing and Firewall from the
  devices in use, or a technomancer's attributes, whatever the file says. So what differs, such as
  values that were swapped, is in the modifiers for them. It adds nothing to a 0.
- It counts only the first specialization of a skill, and an expertise.
- Notes and descriptions are HTML there, so `<` and `&` are escaped.
- It shows no Magic unless the character is awakened. The Infected are entered as adepts.
- Exotic weapons are in groups there, and here each is a specialization of its own.
- Its sheet only lists some types of gear, and a martial arts technique only under an art.
- Each thing needs an `_id` of 16 letters and digits, and a name.

## SR4 on FoundryVTT: what arrives

`tools/tabletop/sr4.mjs` runs the module and the import of the system without FoundryVTT, on about
sixty of Chummer's own characters, a mystic adept and one who has every skill. Attributes, Essence,
monitors, armor, the dice pools of all skills, each weapon's damage, AP, skill, recoil and reach and
the points of each power come out as here, or a note at the export gives both numbers. All that is
owned is there by name. Nobody has opened such a file in FoundryVTT itself yet.

| | |
|---|---|
| Attributes, skills, qualities, contacts, spells, powers, complex forms, mentor spirit | yes |
| Weapons, armor, gear, commlinks, augmentations | yes, with what is fitted to them |
| Vehicles, spirits, sprites | as actors of their own; vehicles' weapons as a line among the parts |
| Damage taken, nuyen, karma, Street Cred, Notoriety, Public Awareness | yes |
| Tradition, stream, grades | also in the notes, as there is no field for all of them |
| Bonus dice of skills, single weapons and ammunition, spent Edge, extra Initiative passes and monitor boxes | no: the notes at the export name them |
| Martial arts, critter powers, notes on single things | no |

Things that are easy to get wrong:

- Augmentations, powers and qualities bring no bonuses there. So the attributes have them already,
  and their maximum is raised where the system would cut them off.
- It takes the penalty for heavy armor off Agility and Reaction itself, by other rules than ours.
  So the file has both without it. Armor arrives taken off.
- It drops active skills it doesn't know without a word: those for animals, Flight, and all but one
  exotic skill of a kind. They stand among the knowledge skills, which can have any attribute.
- It finds a weapon's skill only by its category, and grenades and spurs have none. They get the
  category of their skill.
- Ammunition whose damage takes the place of the weapon's needs a `weaponbonus` with parts, as in
  Chummer's data; in the flat fields of the printed file it would be added.
- It gives two dice to every weapon with "smart" in the name of a part, whether the character has a
  smartlink or not, and two for a specialization when that is ticked.
- It adds what weapon and armor modifications bring, so these are 0 and the total is in the thing.
- An adept's power costs its price times the levels, so one with dearer levels gets the average.
- It works out Essence from what each implant took, with the grade and the lower sum halved.
- A skill never rolls less than one die there.

## Importing from there

Not built, for these reasons:

- A character here is a list of decisions with their prices, from which everything else is worked
  out. An actor in FoundryVTT, which can save any as JSON ("Export Data"), only has the results:
  not what was paid for, how, or what an augmentation adds. Whoever read it back would get a
  character without a history, whose numbers no longer follow its things.
- What our own files bring there is still here, so nothing would be won by the way back.
- No export of a character was found in the Roll20 sheets.

What does change at the table is little: damage, Edge, nuyen, karma. Taking only that back from an
actor would be possible and is an item of its own in the backlog (PF-58).

## What must not be in these files

The Genesis format has a `description` for every thing, and Foundry's items have one too. They only
get the page, the player's own notes and names of contents: texts read from someone's own books never leave their machine (`docs/book-texts.md`).
Foundry's SR5 system looks for each thing in its own compendia, by the id of Chummer's data and then
by the name, and fills in what it finds there.
