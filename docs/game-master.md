# The game master's screen

"Game master…" in a campaign shows its characters side by side, and a fight. This page has the details and the rules behind
them. To set up a campaign and run a session step by step, read [Running a campaign](campaign-guide.md).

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
- **Opponents who come back.** "Make a character of them…", at an opponent before or in a fight, makes a character of the
  campaign from the stat block. It is marked for the [game master only](campaign-guide.md#characters-that-the-players-dont-know-of)
  unless you untick that, and is on the other side. From then on it can get karma, nuyen, gear and damage like any other.
  - Attributes and skills are those without augmentations, which are added by its implants and powers. Essence is what is printed.
    Edge is the Professional Rating, as far as the metatype allows it.
  - Implants, gear, weapons, spells and powers are taken from the game data if it has them by the printed name. Extras such as
    "w/ laser sight" and initiation aren't added.
  - The app then lists what it didn't find and which attributes come to something else than the book prints. Add what matters to you by
    hand. The whole stat block is in the character's notes.
- **Prime runners.** The books only have rules to build them, so they are characters of the campaign.
  Tick "On the other side" at one: it doesn't join with the whole group, and that outlasts the fight.
  Neither do those that are for the [game master only](campaign-guide.md#characters-that-the-players-dont-know-of).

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

## Hosts and IC (`src/host.ts`, `model/host.rs`)

"A host with IC…" (SR4: "A node with IC…") adds one to the fight. It is part of the fight, and goes when that ends.
SR4A p. 236-238, SR5 p. 246-249, SR6 core p. 185-187.

| | Initiative | Boxes | Attack | Damage takes dice |
|---|---|---|---|---|
| SR4 | rating + Response of the node, 3 passes | 8 + half the rating | rating + program | yes |
| SR5 | Data Processing + rating, 4D6 | 8 + half the host's rating | rating x 2, limited | no (p. 228) |
| SR6 | Data Processing x 2, 3D6 | rating x 2 | rating x 2, with the host's Attack Rating | no |

- The numbers of IC follow the host: change the host, and all that runs in it changes.
- SR5 and SR6: one of each kind, as many as the rating, and one launched at the beginning of each turn.
  Before the fight begins any number can run. IC that has crashed makes room for another one like it.
- Tick who is inside. Each piece of IC then shows what they roll against it, with their wounds. Damage of
  their device, boosts and Full Matrix Defense aren't in that number.
- SR5: marks of the host are the "Marks on you" of the character, under the name of the host. They are saved
  with the character, like damage, and stay after the fight. At an Overwatch Score of 40 the host can take
  its three marks at once.
- SR4: an alert, and the two extended tests that throw somebody out. All IC that runs counts for the first.
- What a hit does is a text. Lost attributes, link-lock and crashed programs are up to the table.
- Readings: the SR5 book gives no Initiative attribute for IC, which has no Intuition; the rating stands in
  for it, as a Device Rating does for mental attributes (p. 237). SR6 takes dice for damaged devices
  (p. 174), and IC is none.

The IC of the SR5 core rulebook comes from Chummer's data. The rest are entries of the kind `hosts/ic`, read
by `crates/data/src/ic.rs`: for SR5 in the private files below, for SR6 in `vendor/sr6-book/corrections/`. The
defense is an attribute and one of the icon, or `none`. `{Icon: Rating}` and the like become numbers of
the host. This one is invented:

```json
[{ "kind": "hosts/ic", "add": "goose", "name": "Goose", "source": "SR5", "page": "1",
   "set": { "defense": "CHA Sleaze", "limit": "Attack", "effect": "{Icon: Rating} feathers fly" } }]
```

```json
[{ "add": { "kind": "hosts/ic", "id": "sr6-hosts-ic-goose", "name": "Goose", "category": "", "source": "SR6",
   "page": "1", "defense": "CHA Sleaze", "effect": "{Icon: Rating} feathers fly" } }]
```

## Maneuvers of a team (`src/tactics.ts`, `model/tactics.rs`)

Run & Gun p. 98-102 (SR5), Firing Squad p. 86-89 (SR6). SR4 has no such rules: a maneuver there is one that you
type. "A maneuver…" asks for the team, whose first member leads, the maneuver, the hits and who had a
glitch. The result is a modifier of the place, for those in the team or on the other side only.

- SR5: it lasts for the Combat Turn. If it fails, everybody in the team loses as many dice for defense as the
  maneuver would have given, in this pass, and after a critical glitch for the whole turn. Whoever has a glitch
  in a maneuver that succeeds pays alone.
- SR6: it lasts for the round, since the book names no time. Changes of the Attack and Defense Rating, damage
  and Initiative are notes. Two hits more than needed give the leader a point of Edge.
- Everybody on the other side is an enemy. Countering a maneuver by an opposed test is up to the table.

Maneuvers from the books are entries of the kind `tactics/maneuvers`, read by `crates/data/src/tactics.rs`. A
change is one of `all`, `attack`, `defense`, `sight`, `ar`, `dr`, `dv` and `initiative`, with an amount, or with
one for so many hits (`1/2`). `hits` 0: the hits only say how much it does. These are invented:

```json
[{ "kind": "tactics/maneuvers", "add": "goose-step", "name": "Goose Step", "source": "RG", "page": "1",
   "set": { "hits": "9", "team": "defense 7, attack 1/5", "enemy": "all -6", "note": "Only for geese" } }]
```

```json
[{ "add": { "kind": "tactics/maneuvers", "id": "fs-tactics-maneuvers-goose-step", "name": "Goose Step", "category": "",
   "source": "FS", "page": "1", "hits": "9", "team": "dr 7", "enemy": "", "note": "Only for geese" } }]
```

## Chases (`src/chase.ts`, `model/chase.rs`)

SR4A p. 167-171, SR5 p. 199-205. "A chase…" adds one to the fight. It is part of the fight, and goes when that ends.
**SR6 has no chase rules** in the core rulebook, the Companion or Firing Squad, so there is no button.

Whoever flees is the quarry, the others are the pursuers. A character joins with a vehicle of their own: dice and
numbers come from the sheet, with wounds, sustained magic, load, noise and the place, as on the play screen. "How …
drives" says whether they are jumped in: in SR5 the control rig then raises Handling and Speed and lowers thresholds
to no less than 1 (p. 201, 452). Everything else is typed. Initiative is that of the fight.

| | SR4 | SR5 |
|---|---|---|
| Range | one for everybody | one for each pursuer |
| Each turn begins | with a test of each driver; the winner may change the range | with the environment, which says whether Speed or Handling limits |
| A driver's one action | break off, cut off, maneuver, ram | catch up, break away, cut off, ram, stunt |
| Away for good | three turns in a row at Long | out of Extreme, or a stunt that isn't followed there |
| No action | out of control, then a crash | out of control for a turn, then the Pilot takes over (p. 202) |

- Tests that an action brings (avoid a crash, keep them in sight, follow a stunt) wait on the screen until they
  are settled, also after leaving it.
- The threshold is the game master's; the terrain is added to it. Only the thresholds of a ram (SR4) and the net
  hits of a cut off (SR5) come from the rules.
- SR5: while a vehicle is out of control, its driver can only regain control (p. 203). SR4 only takes 2 dice.
- SR4: the Speed of all on a side is added up for stunts (p. 171). For the test that opens a turn (p. 170) the book
  names no sum; the fastest of each side are compared.
- SR5: if several flee, a pursuer has one range to all of them. The tests that both drivers make after a ram by
  p. 203 aren't used, as the chase action on p. 204 has none.
- The road's Handling and Speed count, not those off the road.
- SR4: damage of a ram depends on the speed, so the screen names Body and leaves the table on p. 169 to you.
  SR5: Body and net hits, by the chase rules on p. 204, not by the table on p. 203.
- Left to the table: ties, glitches, more than two sides, the lower threshold for VR in SR4, called shots
  at vehicles, and damage to vehicles and passengers.
- Not built: the other chase rules of Rigger 5.0 (p. 173-182) and aerial combat in War! (p. 141-144).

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
