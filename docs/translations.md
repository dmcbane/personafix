# Translations

Only what is shown is translated. What is stored, compared, exported or given to plugins stays
English, and names from the game data are how things are found. A character made in German is stored
byte for byte as in English; `e2e/scenarios/i18n.mjs` checks that.

## Where the texts are

- The English text in the code is the key. There is no English file.
- `apps/desktop/src/lang/<code>/<area>.json` has the texts of a language. All its files are put
  together, so each area can have its own, which avoids merge conflicts. The names of the files mean nothing.
- `apps/desktop/src/lang/languages.json` lists the languages. `complete: true` makes a missing text
  an error, and takes the note "Not finished yet" away.
- Names of game things come from Chummer's `*_data.xml`, by `make migrate`, into the table `names` of
  `game_data.db`. Never copy them, or Chummer's interface texts, into the repository. SR6 has none: its skills and
  metatypes are called as in SR5, and `crates/data/src/names.rs` has a few words of our own. Entries of its books don't belong there.
  Chummer has no Spanish: skills, skill groups and metatypes have words of our own in `names/spanish.rs`, and everything else of the game data stays English.

## Add a text

In TypeScript, with `lang` imported:

| For | Write |
|---|---|
| a text | `t("Add")`, `t("Raise {name}", { name: … })` |
| a word with two meanings | `tIn("vehicle", "Body")`, with the key `Body @vehicle` |
| what depends on a number | `tn(n, "{n} page", "{n} pages")`, with the key `{n} page \| {n} pages` |
| a sentence with elements in it | `rich("Costs {karma} now", { karma: <b>5</b> })` |
| a constant | `k("Add")` where it is written, `t(…)` where it is shown |
| something of the game data | `name("qualities/qualities", q.name)`; `anything(…)` if it can be of any kind |
| a number | `num(n)`, `num(n, 2)` |
| a message from Rust | `said(message)` |
| lists and searches | `sorted(list, (x) => name(…))`, `finds(search, x.name, name(…))` |
| a number that isn't grouped in English | `decimal(n)` |
| a word that goes on in a sentence | `within(t(…))`: "Search armor…", where German keeps its capital |

Who translates a prop: **the caller gives text (`label`, `title`, `hint`, `unit`) already translated, and no component
calls `t(prop)`; what says which thing it is (a kind, an English name, the value of an option) is given in English, and the component shows it with `name(…)`.**
A list of options has `<option value={english}>` with the shown name in it, so that what is chosen stays English.

Never join pieces of a sentence: other languages have another order. `value`, comparisons and what is
sent or stored keep the English text.

In Rust the rules never know the language. They return `Said`, a template with its parts:
`say!("{name} is listed twice", name = name("qualities/qualities", &q.name))`, or `say_n!` with a number.
`word(k("Force"))` is a word of our own, `skill_name(…)` the name of a skill. To translate a kind of
message that is still a `String`: change the type to `Said`, write `say!`, and show it with `said(…)`.
`Said::untranslated(text)` is for texts that come from elsewhere. What is stored takes `.english` in TypeScript and `.to_string()` in Rust.
Sheets have `s.t("…")`, `s.t_in(…)`, `s.name(…)`, `s.terms(…)`, and `s.language.said(…)`.

## Tools

- `node tools/i18n/check.mjs` (in `make lint` and CI) finds unknown and unused keys, wrong places and
  missing forms, and counts what is missing.
- `node tools/i18n/check.mjs --missing de apps/desktop/src/components/magic` gives the missing texts of a folder as JSON,
  ready to be filled in and saved as a file of the language.
- `node tools/i18n/wrap.mjs --list <paths>` lists plain texts in components; `--write` puts `t()` around the
  easy ones and lists the rest. Read the result: it can't tell a name of the game data from a word.
- The language "⟦Marked⟧" (only in `make dev` and the browser tests) puts marks around all that can be
  translated. `E2E_LANGUAGE=x-marked` runs all browser scenarios in it, and `window.unmarked()` lists what has no marks.

## Add a language

1. Add it to `languages.json`: code, its own name, `complete: false`.
2. Fill in `check.mjs --missing <code>`, save it under `src/lang/<code>/`, and run the check. Plurals need
   every form that the language has, such as `{"one": …, "other": …}`; Japanese only has `other`.
3. For names of game things it needs a `*_data.xml` of that code in Chummer; see `crates/migrate/src/names.rs`.
4. PDF files use the fonts of the computer, besides those that come with Typst. For a script that needs one,
   name it in `apps/desktop/src-tauri/src/pages/fonts.rs`, so that the message says what to install.

## German words

Our own choices, where another word would do as well. The player is "du", and texts are short.

| English | German | Not |
|---|---|---|
| Skills | Fertigkeiten | Fähigkeiten |
| Qualities | Eigenschaften | Vorteile (that is the advantage of a martial art) |
| Augmentations | Implantate | |
| Gear | Ausrüstung | |
| Contact; its connection rating; loyalty | Connection; Einfluss; Loyalität | Kontakt |
| Kit | Paket | |
| Rating, level | Stufe | |
| Grade (of an augmentation, an initiate) | Grad | |
| Force | Kraftstufe | |
| BP | GP | |
| Priority (A to E) | Priorität | Stufe |
| Life module | Lebensmodul | |
| Kind of magic user ("Tradition" on the Priority tab) | Richtung | Tradition (Hermetic, Shamanic) |
| Hit; glitch; critical glitch | Erfolg; Patzer; kritischer Patzer | |
| Dice pool, dice; d6 | Würfel; W6 | |
| Pass; combat turn | Durchgang; Kampfrunde | |
| Damage box; monitor; Overflow | Kästchen; Zustandsmonitor; überzählig | |
| Wound modifier | Verletzungsmodifikator | |
| AP; Accuracy; Recoil | DK; Präzision; Rückstoß | |
| Reach (melee); range | Reichweite | |
| Mount; slots; capacity | Halterung; Plätze; Kapazität | |
| Cost, price | Preis; "Kostet …" in a sentence | Kosten |
| Availability | Verfügbarkeit | |
| Body (of a person; of a vehicle) | Konstitution; Rumpf | |
| Sheet | Bogen | |
| Raise; lower | steigern; senken | erhöhen |
| Buy; take; learn; add; remove | kaufen; nehmen; lernen; hinzufügen; entfernen | |
| Delete (for good) | löschen | |
| Choose | wählen | auswählen |
| Notes | Notizen | |
| Bonus by hand | Bonus von Hand | |
| Hub; game master | Hub; Spielleitung | Spielleiter |
| Copy (on a hub); share; send | Kopie; teilen; senden | |
| Lock out (a computer) | aussperren | sperren |
| Leave; forget (a hub) | verlassen; vergessen | |
