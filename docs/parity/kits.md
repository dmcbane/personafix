# Kits

Several things bought at once for a new character. Code: `crates/data/src/packs.rs`.

- **Of the game data** (`packs/packs`; SR4 172, SR5 80): attributes, skills, qualities, spells, powers,
  complex forms, spirits and things with their parts, each bought by its name as if the player had
  chosen it. Prices, Essence and what doesn't fit come from the same rules as in the shop.
- **The player's own**: belongings of a character with everything in them, by name and edition, in
  `kits.json` next to the app's other data. They work in all editions, also for characters in play:
  their things can be saved as a kit, and a kit be bought.

A kit shows what is in it, the price, and notes about what it lacks or still needs. One with something
from a book that isn't in use can't be added.

Decided here:

- Attributes are written for a human: another metatype gets as far below its maximum. Edge stays as it
  is unless the kit names it. Magic and Resonance only for those who have them.
- A skill in a group of the character is left out, with a note. A new group takes the place of its skills.
- A kit's own number of nuyen points only counts when the player has set the points by hand. In 107 of
  141 kits it is the price of what they name, rounded up. In 34 it isn't, and that is the data, not us:
  the prices of their entries haven't changed since the kits were written. 15 are rounded down; 9 are
  exactly right without one of their things (a focus, a sensor, two of three Knowsofts); 10 are more
  than everything in them costs, or less without one thing accounting for it. The tests name them.
- A weapon for a vehicle goes on its first free mount, or in the vehicle with a note if it has none.
- Of entries that share a name, the kit's category says which.
- A rating the kit makes lower than it was is noted.
- A kit that brings a martial art asks which one.
- Three SR5 kits name something the game data doesn't have (a helmet, twice a silencer). They come
  without it and say so.
