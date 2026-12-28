# Virtual tabletops: what each edition has, and what it reads

Looked up on 2026-12-28 in the public repositories of the systems and sheets. Formats were
learned from their importers; personafix writes them with code of its own.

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

1. **SR5, Chummer's exported JSON**: one file for Foundry and for both Roll20 sheets.
   This is not the `.chum5` file that personafix writes already: it is Chummer's *printed*
   character, with totals, dice pools and English names (`name_english`, `total`, …).
2. **SR4, Chummer's printed XML**: for the Foundry module. The `.chum` file does not do, as it
   has no `base` and `total` for the attributes.
3. **SR6, an actor for Foundry**: an actor document of the type `Player` with its items.
4. **SR6, Genesis JSON**: for the two Roll20 sheets.

## Importing from there

Not worked out yet. Foundry exports any actor as JSON, so a way back exists in principle; the
Roll20 sheets above were only searched for import.

## What must not be in these files

The Genesis format has a `description` for every thing, and Foundry's items have one too. They stay
empty: texts read from someone's own books never leave their machine (`docs/book-texts.md`). The
systems fill in such things from their own compendia where they have them.
