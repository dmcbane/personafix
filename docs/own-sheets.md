# Your own character sheets

The sheet view (**Sheets** on a character, **Sheets…** in the list of characters) offers sheets for
all editions, and prints them or saves them as PDF, HTML or text. If none of them has what you want,
write one yourself.

1. In the sheet view, open **Your own sheets**, choose a folder and press **Add the example**.
2. Open `example.sheet` in any text editor, change it and save it under a new name that ends in
   `.sheet`.
3. Press **Read again**. The sheet is now among the kinds, as "Own: …". If something in it can't be
   understood, the line and the reason are shown.

A sheet can only pick from what the app's own sheets say. It can't run anything, open files or use
the network, so a sheet that someone else wrote is safe to try.

**Chummer's sheets don't work here.** They are XSL programs for the inside of Chummer's own files.

## What a sheet looks like

```
name: Quick look
editions: SR5 SR6

# {name}
A {identity.metatype}.
@if identity.player
Played by {identity.player}.
@end

@section monitors

## Fighting
| Weapon | Damage> | Dice> |
@each weapons
| {weapon} | {damage} | {dice} |
@end

@if spells
@section spells: spell, dice, drain
@end
```

The first lines say what the sheet is called and which editions it is for (without `editions:`, for
all). They end with an empty line. After that, each line is one of these:

| Line | What it does |
|------|--------------|
| `# Text` | the title of the sheet; without it, the character's name |
| `## Text` | a heading |
| `@section gear` | a whole part of the app's own sheets |
| `@section gear: name, rating` | only these fields of it, in this order |
| `\| … \| … \|` | a row of a table. The first one is its head; `>` at the end of a column's name puts the column to the right |
| `@each weapons` … `@end` | the lines between once for each thing in that part |
| `@if spells` … `@end` | the lines between only if the character has that part. `@if attributes.magic` asks for one number |
| an empty line | ends a text or table |
| anything else | text |

In titles, texts and tables, `{attributes.body}` stands for a number of a part, and between `@each`
and `@end`, `{weapon}` for a field of the thing it is at. `{name}`, `{edition}` and `{about}`
(edition, metatype and kind of magic) work everywhere. `{details}` is what the app's sheets say below
the row of a thing, and `{title}` the name of a vehicle.

Some parts list more than one kind of thing: `weapons` has those at hand, with their dice, and below
them all others. `@each` goes through the things that have all fields you write between it and
`@end`. A picture is on a sheet only once.

A file can have 64 KB, a table 20 columns, and `@if` can be five deep. If a sheet gets very long
(some hundred pages), the rest is left out and the sheet view says so.

## Parts and their fields

If a character has no field of that name, the sheet view says so and lists those it has. Fields that
only some editions have are marked.

| Part | Numbers, as `{part.number}` | Fields of its things |
|------|------|------|
| `portrait` | | |
| `identity` | `alias` `player` `metatype` `category` `sex` `age` `height` `weight` `eyes` `hair` `skin` `karma` `nuyen` `career_karma` | |
| `attributes` | `body` `agility` `reaction` `strength` `willpower` `logic` `intuition` `charisma` `edge` `essence` `magic` `resonance` | |
| `values` | `initiative` `armor` `initiation` `submersion`; SR5: `limit_physical` `limit_mental` `limit_social` `limit_astral` | `test` `dice` |
| `monitors` | | |
| `movement` | | `way` `walk` `run` `sprint` |
| `skills` | | `skill` `attribute` `rating` `dice` `category` |
| `groups` | | `group` `rating` |
| `knowledge` | | `skill` `category` `rating` `dice` |
| `qualities` | | `quality` `cost` `place` |
| `critter` | | `power` `rating` `place` |
| `martial` | | `art` `kind` `rating` `place` |
| `weapons` | | `weapon` `dice` `damage` `mode` `ammo`; SR4 and SR5: `ap` `reach` `recoil` `conceal`; SR5: `accuracy`; SR6: `attack_rating` |
| `armor` `augmentations` `gear` `lifestyles` `other` | | `name` `rating` `quantity` `facts` `place` |
| `drugs` | | `name` `quantity` `facts` |
| `power_tests` (SR6) | | `name` `dice` `against` |
| `tradition` | `tradition` `drain` `stream` `fading` `power_points` | |
| `spells` | | `spell` `category` `type` `range` `duration` `damage` `dice` `drain` `place` |
| `powers` | | `power` `level` `points` `place` |
| `spirits` `sprites` | | SR4 and SR5: `name` `called` `force` `services` `facts`; SR6: `spirit` or `sprite` |
| `foci` | | `focus` `force` `facts`; SR4 and SR5: `karma` |
| `initiation` | | `name` `kind` `grade` `place` |
| `persona` | `attack` `sleaze` `data_processing` `firewall`; SR4: `response` `signal` `system` | |
| `forms` | | `form` `target` `duration` `dice` `fading` `place` |
| `matrix` | `initiative_ar` `initiative_cold_sim` `initiative_hot_sim`; SR4: `initiative_vr` | `device` `rating` `boxes`, `action` `dice` `limit` |
| `vehicles` | | `title` `handling` `speed` `acceleration` `body` `armor` `pilot` `sensor` `seats` `boxes` |
| `contacts` | | `name` `archetype` `connection` `loyalty` |
| `reputation` | | `what` `faction` `total` |
| `background` `notes` `dossier` | | |
| `calendar` | | `year` `week` `notes` |
| `house_rules` | | `name` `value` `usual` |
| `accounts` | | `date` `reason` `karma` `nuyen` `karma_left` `nuyen_left` |
| `reminders` | | `source` `text` |
