# SR4 characters by priorities

Runner's Companion (p. 38-40) makes SR4 characters with priorities. Chummer has no data for it, and
its table can't be in this repository. The method is offered once you enter the table from your own
book:

1. Write it to a file in `vendor/sr4-book/corrections/` (that folder is ignored by Git), such as
   `priority.json`. All numbers below are invented, and
   they are text, as everywhere in the SR4 data.
2. Run `make migrate`.

```json
[{
  "kind": "priorities/sr4", "add": "runners-companion", "name": "Priority", "source": "RC", "page": "38",
  "set": {
    "nuyen": {"A": "90000", "B": "60000", "C": "30000", "D": "9000", "E": "2000"},
    "rules": {"free_knowledge": "4"},
    "table": {
      "heritage": {"A": {"Human": "9", "Ork": "7"}, "B": {"Human": "7"}},
      "sapient": {"A": "3"},
      "talents": {
        "A": [{"tradition": "Magician", "rating": "4", "spells": "6"}, {"tradition": "Technomancer", "rating": "4", "forms": "11"}],
        "C": [{"tradition": "Adept", "rating": "2"}]
      },
      "attributes": {"A": "19", "B": "16", "C": "11", "D": "8", "E": "6"},
      "skills": {"A": {"points": "33", "groups": "3"}, "B": {"points": "27", "groups": "2"}},
      "contacts": {"A": "7", "B": "5", "C": "4", "D": "2", "E": "1"},
      "contactPoints": "4",
      "knack": "D"
    }
  }
}]
```

- `heritage`: special attribute points for each metatype. Leave out what the table marks with a dash.
  Metavariants aren't listed; the app takes the row below. `sapient` is the column of sapient critters.
- `talents`: `tradition` is `Magician`, `Adept`, `MysticAdept` or `Technomancer`; `rating` is Magic or
  Resonance; `forms` are points for complex forms.
- `contactPoints`: what one contact is worth in Connection and Loyalty together.
- `knack`: the letter of those who only have Astral Sight or a knack.
- `free_knowledge`: free knowledge points for each point of Intuition and Logic.

`make test-sr4-book` checks it, with the book's own example if you write that to
`vendor/sr4-book/priorities/` (the format is in `crates/data/tests/sr4_corrections.rs`).

What the pages leave open, and how the app reads it: a specialization costs one skill point; enemies
bring no points; the number of spells is that of the letter, whatever the rating of Spellcasting is,
as in the example on p. 40; martial arts count as positive qualities; bonded foci, spirits, sprites,
initiation and submersion can't be bought. Files for Chummer can't hold priorities, and the app says
so at export.
