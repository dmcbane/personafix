# The game master's screen

"Game master…" in a campaign shows its characters side by side, and a fight.

## What it reads and what it changes

- **Characters of the campaign.** Whoever has the file is their owner. Damage that is clicked here is
  the character's own damage, one event in its history, as on its play screen. Nothing else of a
  character is changed. The fight only knows its id.
- **Copies from a hub.** They are pages to read, so the game master types the numbers that count:
  Initiative, dice, boxes. Damage of a copy is only in the fight. Nothing is sent to the hub.
- **Opponents.** Begin with one of the books, with one that you saved, or with nobody. Everything can
  be changed before they join and in the fight, where each has a copy of its own. "Save for later"
  keeps one in the campaign file (`opponents`, migration 17); an entry of a book is never changed.
  Someone invented who helps the group: untick "On the other side" at them.
- **Prime runners.** The books only have rules to build them, so they are characters of the campaign.
  Tick "On the other side" at one: it doesn't join with the whole group, and that outlasts the fight.

The fight is one record for each campaign (`fights`, migration 16; `model/fight.rs`). It is saved a
moment after each change and when the screen is left. If that fails, the screen says so and stays. Ending it deletes it.

## The place (`src/surroundings.ts`, `src/store/scene.ts`)

What the game master sets under "The place" changes the dice of everybody: on this screen, on the play
screen of each character and in the stat blocks. It belongs to the campaign (table `surroundings`), never
to a character: "Nothing special any more" brings all back as it was, but for how somebody sees. Each pool names what changed it.

| | Shots | Close combat, noticing | Spells | Other magic, astral skills | Drain | Defense | Matrix |
|---|---|---|---|---|---|---|---|
| Light, mist: SR4 (SR4A p. 136, 152, 157, 177) | yes | yes | yes | | | | |
| Light, rain or fog: SR5 (core p. 135, 173-175, 187, 281) | yes | yes | yes | | | yes | |
| Wind and range: SR5 | yes | | | | | | |
| Background count: SR4 (Street Magic p. 118) | | | yes | yes, not astral skills | reminder | | |
| Background count: SR5 (Street Grimoire p. 32) | | | yes | yes | yes | | |
| Noise: SR5, SR6 (core p. 230; core p. 177) | | | | | | | yes |

- SR4 has one condition at a time, and whoever has more than one way of seeing uses the best.
- SR5 counts only the worst condition; two that are equally bad count as the next step (p. 173). The range
  of the next shot is chosen on the play screen.
- SR6 takes no dice for light and weather (core p. 118); that somebody is blinded is a status.
- How somebody sees is read from the names of qualities and of gear in use, and can be ticked by hand,
  as can what doesn't affect them (Home Ground, an aspected domain, a cable).
- Another modifier can have any reason and be for one kind of test. That is the way for zones of spam or
  static, hostile places and whatever else the books leave to the game master.
- Noise is added to what the character has, before noise reduction.
- Resisting is left alone, as by wounds, apart from drain.
- Vehicles and drones are only changed by noise and by modifiers for every test, and not at all when they
  act by themselves: what their sensors see is up to the table.
- SR5: light, rain and fog take dice from defense, too. That is how p. 173 reads; the table on p. 189 has
  no such row.
- SR4: when the background count is as high as Magic there is no magic at all. The screen says so but
  doesn't stop a roll.
- Barriers are reminders of what shooting through them does (SR4A p. 166, SR5 p. 197, SR6 core p. 111),
  with a monitor for a square meter in SR4 and SR5. Nothing is taken from a roll for them.
- Lost Force of foci, spells and spirits, and adept powers that go with lost Magic, are up to the table.

The tables on sight aren't in the repository. They are entries of the kind `surroundings/sight` in the same
private files as the opponents below, read by `crates/data/src/surroundings.rs`. SR4 has a row for each of
`dark`, `partial`, `glare`, `mist`, `thick` and `thermal`, with the dice for ordinary, low-light,
thermographic and ultrasound vision. SR5 has one row, `steps`, with the dice for no condition, the three
steps, and two conditions at the worst step. The numbers here are invented:

```json
[{ "kind": "surroundings/sight", "add": "dark", "name": "Darkness", "source": "SR4", "page": "1",
   "set": { "dice": "-9 -8 -7 -5" } }]
```

## Groups of opponents (`src/fight.ts`)

Those with the same "Belongs to" and Professional Rating are one group. SR4A p. 280-281, SR5 p. 379-381,
SR6 core p. 203-204.

- They share one roll for Initiative; wounds still slow each one alone. A lieutenant rolls alone, and in
  SR4 and SR5 goes before the own group if the scores are the same. Whoever was given another Initiative
  rolls alone, too.
- Their Edge is the Professional Rating. It breaks ties as well. SR6 allows it once in a round.
  For a lieutenant's Leadership, raise the rating by one: the Edge rises with it.
- There is one monitor: 8 and half of Body or Willpower, rounded up. SR6 lieutenants add their rating.
- In SR6 they lose a die for each two boxes, in SR4 and SR5 for each three.
- The screen says when so many are lost that the others give up:

| | the first one | over a quarter | over half | over three quarters | never |
|---|---|---|---|---|---|
| SR4 | | 0 | 1-2 | 3-4 | 5-6 |
| SR5 | 0 | 1-2 | 3-4 | | 5-6 |
| SR6 | 0 | 1-4 | 5-7 | | 8-10 |

## Opponents from your books

The repository has none. They are entries of the kind `opponents/opponents` in `game_data.db`, read by
`crates/data/src/opponents.rs`, and `make migrate` takes them from your own files:

- SR6: the extractor reads the core book and Firing Squad (`tools/sr6_book/extract.py`).
- SR4 and SR5: `vendor/sr4-book/corrections/*.json` and `vendor/sr5-book/corrections/*.json`, lists of

```json
{ "kind": "opponents/opponents", "add": "own-goose", "name": "Goose", "source": "SR5", "page": "1",
  "set": { "category": "Pond", "professionalRating": "2", "lieutenant": "True",
    "attributes": { "bod": "3", "agi": "4(5)", "rea": "3", "str": "2", "wil": "3", "log": "1", "int": "4", "cha": "2", "ess": "5.8" },
    "initiative": "7", "initiativeDice": "1", "conditionMonitor": "10", "armor": "2",
    "skills": "Honking (Loud) 3 (+2), Noise skill group 4",
    "lines": [{ "label": "Gear", "texts": ["Beak", "Feathers"] }, { "label": "Notes", "texts": "Swims" }] } }
```

All values are text. "4(5)" is 4, and 5 with augmentations; the fight uses the second. `initiativeDice`
are passes in SR4. What can't be read is an error with the name of the entry. Numbers stay as the books
print them, even where they don't fit the book's own formula. Opponents of adventures aren't included.

## The order (`src/fight.ts`)

| | Score | Passes | Ties |
|---|---|---|---|
| SR4 (SR4A p. 144-145) | Initiative + hits, for the whole turn | as many as somebody has | Edge, Initiative, Reaction |
| SR5 (core p. 159-160) | Initiative + dice, 10 less after each pass | while somebody is above 0 | Edge, Reaction, Intuition |
| SR6 (core p. 106-107) | Initiative + dice, once for the fight | one | Edge, Reaction, Intuition |

What is kept is what the dice added. So wounds change the score at once in SR4 and SR5. A score can
be typed for a player who rolls at the table. If nothing breaks a tie, the screen says "tied".

## Left to the table

- Edge for going first or for another pass, delayed actions and interrupts: type the new score, or let
  somebody act out of order by it.
- SR6 attacks of a whole group (core p. 114), and the Composure test of someone who has more boxes than
  the rating (p. 203).
- SR6 names injuries among what can change a score (p. 107) but no amount; its wound modifier takes
  dice from tests (p. 38). So wounds change no score by themselves, here and on the play screen.
- In SR5, someone at 0 or less isn't in the order. The Free Action that is left is up to the table.
- Overflow can't be clicked, as on the play screen.
- An opponent with a full monitor is down. Whether it gives up earlier is the game master's decision, and so is what happens when the screen says that a group does.
