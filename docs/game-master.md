# The game master's screen

"Game master…" in a campaign shows its characters side by side, and a fight.

## What it reads and what it changes

- **Characters of the campaign.** Whoever has the file is their owner. Damage that is clicked here is
  the character's own damage, one event in its history, as on its play screen. Nothing else of a
  character is changed. The fight only knows its id.
- **Copies from a hub.** They are pages to read, so the game master types the numbers that count:
  Initiative, dice, boxes. Damage of a copy is only in the fight. Nothing is sent to the hub.
- **Opponents.** Made up on the spot, one or several of a kind. They are only in the fight.

The fight is one record for each campaign (`fights`, migration 16; `model/fight.rs`). It is saved a
moment after each change and when the screen is left. If that fails, the screen says so and stays. Ending it deletes it.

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
- Opponents lose a die for each three boxes, as people do. Other wound rules are typed.
- SR6 names injuries among what can change a score (p. 107) but no amount; its wound modifier takes
  dice from tests (p. 38). So wounds change no score by themselves, here and on the play screen.
- In SR5, someone at 0 or less isn't in the order. The Free Action that is left is up to the table.
- Overflow can't be clicked, as on the play screen.
- An opponent with a full monitor is down. Whether it gives up earlier is the game master's decision.
