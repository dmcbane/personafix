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
2. **SR4, Chummer's printed XML**: for the Foundry module. The `.chum` file does not do, as it
   has no `base` and `total` for the attributes.
3. **SR6, an actor for Foundry**: an actor document of the type `Player` with its items.
4. **SR6, Genesis JSON**: for the two Roll20 sheets.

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

## Importing from there

Not worked out yet. Foundry exports any actor as JSON, so a way back exists in principle; the
Roll20 sheets above were only searched for import.

## What must not be in these files

The Genesis format has a `description` for every thing, and Foundry's items have one too. They stay
empty: texts read from someone's own books never leave their machine (`docs/book-texts.md`).
Foundry's SR5 system looks for each thing in its own compendia, by the id of Chummer's data and then
by the name, and fills in what it finds there.
