# Plugins

A plugin adds to personafix what somebody else has made: character sheets, custom data, and panels
on the character with a small program behind them. This page describes **version 1** of the interface.

## For players

In an open campaign, press **Plugins…**, choose a folder or zip file and press **Look at it**. You see
what is in it and what it wants before anything is installed or run.

- A plugin is switched on for each campaign. That is remembered on your computer and not in the
  campaign's file, so a campaign from somebody else can't switch anything on.
- A plugin can't open files, use the network, or learn the time or anything about your computer.
- It never changes a character by itself. What it proposes is shown in the app's own words, with your
  karma and nuyen before and after, and happens only when you press **Make these changes**.
- Its notes about a character are kept in the campaign's file and in our JSON export, and stay when
  the plugin is gone. A Chummer file never has them.
- One that breaks or takes too long is switched off, and says why. When its files change, it is off
  until you switch it on again.
- Its custom data is among the folders you can choose in the house rules. Its sheets are in the sheet
  view while it is on.

Chummer's plugins don't work here: they are programs for the inside of Chummer.

## What a plugin is made of

```
plugin.json                      what it is and what it wants
module.wasm                      the program, if it has one
sheets/<name>.sheet              see own-sheets.md
custom_data/<edition>/<folder>/  .xml and .json files, see parity/custom-data.md
README.md  LICENSE.md            or .txt
```

Everything else is left behind when it is installed, and the player is told. In a zip file, all this
may be inside one folder. A plugin has at most 1000 files, 8 MB in one and 24 MB in all, 8 levels
deep. Links are refused, as are names that not every kind of computer can have.

```json
{
  "interface": 1,
  "id": "session-log",
  "name": "Session log",
  "version": "1.0",
  "author": "Somebody",
  "description": "Writes down each run.",
  "editions": ["SR5"],
  "wants": ["read_character", "propose_changes", "keep_data"]
}
```

`interface`, `id` and `name` have to be there. The id is 3 to 60 small letters, digits and hyphens,
beginning with a letter; a plugin with the same id takes the place of the older one. Without `editions`
it is for all. Other fields are refused. `wants` says what the program needs beside showing a panel:

| | |
|---|---|
| `read_character` | it is given the character |
| `propose_changes` | it may propose changes |
| `keep_data` | it may keep data for each character |
| `during_creation` | it also runs while a character is being made (since version 0.120.0 of the app; older ones refuse to install such a plugin) |

`plugins/homemade` in the source of the app is a plugin without a program, and `plugins/session-log`
one with a program in Rust.

## The program

A WebAssembly module that turns one JSON text into another. It imports nothing and exports:

| | |
|---|---|
| `memory` | its memory |
| `alloc(length: i32) -> i32` | makes room for the question and returns where |
| `answer(at: i32, length: i32) -> i64` | returns where the answer is, times 2³², plus its length |

It is started anew for each question, so it remembers nothing but its data. It is asked whenever the
character is shown or has changed, and when the player presses one of its buttons.

One question may take 400 million steps and 4 seconds, 32 MB of memory and 256 KB of answer. After
8 seconds for all plugins together, no other one is started. The module has at most 4 MB and 1000 local variables in a function,
no start function, and uses none of the extensions for several results or memories, 64-bit memory,
SIMD or tail calls. What Rust makes for `wasm32-unknown-unknown` fits.

### The question

```json
{
  "interface": 1,
  "event": {"kind": "press", "button": "add", "fields": {"name": "Milk run"}},
  "edition": "SR5",
  "creation": false,
  "character": {
    "name": "Testa",
    "about": "SR5 · Human",
    "parts": {
      "attributes": {"title": "Attributes", "numbers": {"body": "3"}, "things": [], "texts": [], "monitors": []}
    },
    "karma": 12,
    "nuyen": 500,
    "raises": [
      {"what": "attribute", "name": "body", "subject": "", "from": 3, "karma": 20, "blocked": ""}
    ],
    "learns": [
      {"what": "skill", "name": "Pistols", "subject": "", "exotic": false, "karma": 2, "blocked": ""}
    ]
  },
  "data": {"runs": []}
}
```

`event` is `{"kind": "open"}` when the panel is only shown. `character` and `data` are `null` without
the wish for them; `data` also when it has kept none yet. The parts, numbers and things have the names
that sheets use, see [own-sheets.md](own-sheets.md). `raises` is what karma can raise by one now, with
its price, and in `blocked` why it can't be raised. `learns` is the same for skills it doesn't have;
of knowledge skills it only names the category, in `subject`. An `exotic` skill has to be learned for
something.

**While a character is being made** `creation` is true. `karma` and `nuyen` are `null` then, and `raises`
and `learns` are empty. Instead there is `budget`, a list such as
`{"key": "karma", "label": "Karma", "spent": 10, "available": 25, "soft": false}`; `available` is `null`
for a part of another line, and `soft` says that going over it is paid some other way. The character has no
data yet, and what the plugin wants to keep is dropped, which the player is told.

### The answer

```json
{
  "panel": [],
  "problems": ["No run has been written down yet"],
  "changes": [],
  "data": {"runs": []}
}
```

All four can be left out. Fields that aren't described here are refused, and the plugin is switched
off. `problems` are shown among what is wrong with the character, at most 20 of them. `changes` and
`data` are only allowed after a press.

**`panel`** has at most 200 parts, and 3000 pieces with all cells and options. Texts are shown as they
are; there is no HTML. One line has at most 200 letters, a text 5000.

| `kind` | Fields |
|---|---|
| `heading`, `text` | `text` |
| `numbers` | `numbers`: a list of `{"label": "Runs", "value": "3"}` |
| `table` | `columns` (at most 12), `rows` with as many cells each; all are texts |
| `field` | `id`, `label`, `input` (`line`, `text`, `number`, `tick` or `choice`), `value`, `options` of a choice |
| `button` | `id`, `label` |

Ids have up to 40 letters, digits, `-` and `_`, each only once in a panel. A press gives the values of
all fields by their ids, as texts; a tick is `"yes"` or `""`. Nothing checks a number field for you.

**`data`** is any JSON up to 64 KB and 20 levels deep. It takes the place of what was there. If the same
answer has changes, it is only kept when the player accepts them.

**`changes`**, at most 20, happen all together or not at all, in this order:

| `kind` | Fields |
|---|---|
| `karma`, `nuyen` | `amount` (below 0: spent), `reason` |
| `run` | `name`, `date`, `notes`: a run in the history |
| `week` | `year`, `week`, `notes`: the notes of a week in the calendar, instead of what is there |
| `raise` | `what` (`attribute`, `skill`, `skill_group` or `knowledge`), `name`, `subject`, as in `raises` |
| `learn` | `what` (`skill` or `knowledge`), `name`, `subject`: what an exotic skill is for, or the category of a knowledge skill |
| `buy` | `what`, `name`, `rating`, `quantity`, `grade`, `choice` |
| `quality` | `name`, `level`, `choice` |
| `spell` | `name`, `choice` |
| `damage` | `physical`, `stun`: boxes more, or healed (below 0) |

`learn`, `buy`, `quality`, `spell` and `damage` came with version 0.119.0 of the app; older ones switch off a
plugin that proposes them. Fields that a thing doesn't have can be left out.

What is bought or learned is named as in the game data of the table, in English, and nothing else about it
can be said: its numbers, its price and whether the character can have it come from there. `what` of a
purchase is one of `weapons/weapons`, `armor/armors`, `gear/gears`, `cyberware/cyberwares`,
`bioware/biowares`, `vehicles/vehicles` and `drugs/drugs`. A thing that asks for something, such as an
attribute, needs one of its options as `choice`. What a change brings along, such as the quality that
comes with an implant, is shown to the player with it.

The app works out the prices and checks each change by the same rules as the player's own. When one
isn't possible, the player is told why and nothing happens. Things that go into others, such as
modifications, can't be proposed, nor those whose price the player chooses.

While a character is being made only `buy`, `quality` and `spell` can be proposed, by the rules and prices
of creation. The player sees what the budget comes to and what would be wrong with the character then.
Qualities that also change attributes or awaken somebody are refused, as the player has more to choose there.

## Building the sample

```sh
rustup target add wasm32-unknown-unknown
make plugins        # makes plugins/session-log/module.wasm
make test-plugins   # tests it, also as a module in the app
```

Then choose the folder `plugins/session-log` in the app. The app itself and its usual tests don't
need that target.
