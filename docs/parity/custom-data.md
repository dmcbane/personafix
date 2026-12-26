# Custom data

A table's own folders with entries and changes. They are read from where the player keeps them and
never change `game_data.db`. In use they are part of the house rules: `HouseRules.data` lists them
by id, name, version and a fingerprint of their content, in the order in which they are applied. A
character keeps what it owns with all its data, so it stays the same without the folder; the sheet
then says that the folder is missing or has changed.

## The layer

Everything that reads game data takes a pool. `personafix_data::layer::Layer` makes another one:

    let changes: Vec<Change> = ...;
    let layer = Layer::new(&original, edition, &changes, &house).await?;
    // layer.pool is read like the original. The file goes with the layer.

`Change` is the whole interface for whatever wants to alter the game data, such as an editor:

- `Change::Put(CatalogItem)` adds an entry, or replaces the one with the same kind and id.
- `Change::Remove { kind, id }` takes one away.

A `CatalogItem` is a row of the catalogue: kind (`"<file>/<group>"`, such as `gear/gears`), id, name,
category, book, page, and all fields as JSON.

The layer also marks what is from books that aren't selected (`catalog::UNSELECTED`).
`catalog::listed` leaves those out, `catalog::everything` doesn't. New lists have to use `listed`.
The app keeps the last few layers (`AppState::follow`).

## Folders

`personafix_data::custom`:

- `find(path)` reads a folder, or each one inside it that has custom data.
- `check(original, edition, folder)` says how it goes: how many changes were applied, what couldn't
  be used, what found nothing to change, and whether the folder is refused, because a list of the
  app couldn't be read with it.
- `changes(original, edition, folders)` gives the `Change`s of several, each on top of the ones
  before it.
- `clashes(folders)` says which need another one, or can't be used together.

A folder may have a `manifest.xml` (id, version, description, dependencies, incompatibilities).
Without one its name is its id. Files are found by name, also in folders inside:

| Name | Does |
|---|---|
| `override_<file>.xml` or `.json` | replaces the content of entries that are there |
| `custom_<file>.xml` or `.json` | adds entries that aren't there yet |
| `amend_<file>.xml` | changes parts of entries |

`<file>` is a file of the game data, such as `gear`; there may be more words between, such as
`custom_mine_gear.xml`. The files of a folder are used in the order of this table. An entry is found
by its id, or else by its name; further fields count when marked `isidnode="True"`.

### Changing parts

As in Chummer 5a: each element of an `amend_` file stands for the elements of its name in the game
data. Attributes say what happens to them:

| Attribute | |
|---|---|
| `amendoperation` | `recurse` (look inside, usual with children), `replace` (usual for text), `append`, `addnode`, `remove`, `regexreplace` |
| `xpathfilter` | a condition instead of the id or name |
| `addifnotfound` | whether to add what isn't there |
| `regexpattern` | what `regexreplace` looks for |

Conditions know `and`, `or`, `not()`, comparisons, `+`, `-`, paths downwards with `*`, `.`,
`@attribute`, `text()` and conditions of their own, `count`, `contains`, `starts-with`,
`string-length`, `substring`, `normalize-space`, `string`, `number`, `true`, `false`. Patterns can't look
ahead or behind, or refer to their own groups.

Different from Chummer 5a:

- An operation it doesn't know is reported, not taken for the usual one.
- An entry that isn't there is never made up from its id by a change to one of its fields.
- A whole data file (`gear.xml`) in a folder isn't used, nor are translations and sheets.

### JSON

Works in every edition, and is the only form for SR6. The entries are as the catalogue has them:

    { "gears": [ { "name": "Homemade Rope", "category": "Tools", "cost": "5", "source": "Ours" } ] }

An attribute is a field with `@` before its name, the text of an element with attributes is `$text`,
and what is repeated is a list.

### Safety

The files may come from anyone. Links aren't followed; a file may have 8 MB, a folder 32 MB and 1000
files; elements may be 60 deep; entities other than those of XML itself are refused; the work and
the memory that changes cost are limited. Paths never come from a character or a manifest: those
only name ids, which are looked up in the player's own list (`custom_data.json` in the app's
folder). A folder whose files change is not used until it is checked again.

## What works

Ignored tests in `crates/data/src/custom/tests.rs`, with the folders that come with both Chummers:

- Chummer 5a: 57 folders, none refused. 56 have an effect, with 3301 changes; the other one looks
  for a weapon among the accessories. 217 changes find nothing: entries they add are in the game
  data by now, or they are for entries that it hasn't. 2 entries can't be read, because their
  fields are one element too deep.
- ChummerGenSR4: all 6 folders.

## Looking things up

"Look up and edit data" on the start screen goes through the whole catalogue of an edition with
what each of the player's folders adds and changes (`personafix_data::editor`). An entry is told in
words: `personafix_core::engine::bonus_guide` compiles each bonus by itself with the engine that
applies it to characters, so what is shown is what happens. It also says what the app doesn't apply,
and which conditions it doesn't check. `bonus_guide::table` lists the bonuses that can be put
together from fields, `bonus_guide::raw_only` those that the engine knows but that need the raw
view; tests hold both against the engine and the game data.

## Own folders

The app makes folders itself, in `custom_data/<id>/` beside its list, with JSON as above
(`personafix_data::custom::Own`). A file in them, `personafix.own`, marks them as the app's: only
those are written to. What is written is put beside the old and takes its place when it is whole.
A folder of somebody else stays as it is, but can be copied into an own one. Rule files that an own
folder has from such a copy (`amend_...`) are used and kept, but only edited as files.

An own folder is sent as one JSON file (`Bundle`). Reading one is limited in size and in the number
of files and entries; names of files have to be ones that the app itself would write, and the id has to be
an id, because it becomes the name of a folder.

### Entries

`personafix_data::editor::edit` makes the form for a kind out of the entries that there are: which
fields they have, how many have them, and what is usual there. Everything else is in the raw view.
`check` puts the entry in a copy of the folder in memory, and reads that with the code that reads any
custom data; for things that are sold it also asks the shop, and of critters it makes a character. What it refuses can't be saved.

- A new entry has a name of its own in its kind, because the app looks up much by name.
- A changed one is found by its id. SR4's have none, so they keep their names, and where several
  share one, fields that stay the same are marked with `isidnode`.

### Trying it out

The form can try an entry on somebody ordinary or on a character of the open campaign
(`editor::trial`, `commands::try_out`). The events that would give it to them are made and counted
with the game data that their house rules leave, with and without the entry, and
`engine::compare` lists what is different on the sheet. Nothing is written down. Who has a thing
already gets the changed one in its place. What goes in something else is put in the first thing of
the character, or else of the game data, that takes it. Kinds that the sheet doesn't count, such as
spells and lifestyles, can't be tried.

## Written by hand

What a player changes about one thing that a character owns isn't custom data: it is kept with the
thing (`OwnedItem::by_hand`) and in the ledger (`ItemChange::by_hand`, always the whole of it).

- An own name is shown before the game's; rules still look the thing up by the latter.
- An own price takes the place of the one in the game data. Grade, number, parts and discounts are
  counted on top. Changing it in play moves no nuyen. What came with something else stays free.
- A bonus counts for the character while the thing is used, on top of the rest. The form offers it
  where that is so (`engine::by_hand::bonus_counts`): not on vehicles, lifestyles, what is in them,
  or parts of weapons, and in SR6 not on weapons, which only do something for themselves.
  Bonuses that bring something along, such as a quality, aren't offered, because that only happens
  when a thing is acquired.

Bonuses without a thing are items of the kind `custom/bonuses`. They cost nothing, can be switched
off, and add to whatever the rest comes to, also where the best of several would count.

Chummer files: own names, notes and made up bonuses are read and written
(`import-export/src/made_up.rs`). Of what characters own in the saves of `vendor/`, all
18 names, 42 notes and 6 bonuses come through (notes on qualities, spells and powers are only kept for the next export); one more
improvement there is a level of an attribute, which is part of its value already. Chummer has made up
bonuses for the character only, so one on a thing comes back as one of the character. One that Chummer
has no such improvement for is told to the player when the file is written.
