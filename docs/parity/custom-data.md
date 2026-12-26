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
