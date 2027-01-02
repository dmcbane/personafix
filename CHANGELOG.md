# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.152.0] - 2027-01-02

### Added

- The app in Spanish: all its own texts, and the names of skills, skill groups and metatypes. Gear, spells, qualities and
  other names from the game data stay English, as Chummer has no Spanish ones.

## [0.151.0] - 2027-01-02

### Added

- A theme editor in the settings. Any color theme can be cloned, and the copies can be named, changed, cloned again and deleted.
  While you edit, the rest of the window shows what the theme looks like.
- A theme of your own has 17 colors, and a font if you want: one of the app's or any that's installed. The editor names colors
  that are hard to read together, and the settings stay readable whatever the theme looks like.

### Changed

- "System Sans" is the font that's set on the computer. On Linux it was any font without serifs.

### Fixed

- In the light theme, what the system draws itself, such as open lists, is light too.
- The settings can be scrolled when the window is too low for them.

## [0.150.2] - 2026-12-29

The first version with installers.

### Fixed

- The Linux app also starts on systems that aren't brand new: Ubuntu 22.04, Debian 12 and later.
- On Windows, opening a player package no longer fails, or leaves a file behind, when another program looks at the new
  file for a moment.

## [0.150.1] - 2026-12-29

### Fixed

- The installers can be built again.
- Campaigns made on Windows can be opened on other computers, and the other way round.
- On Windows, a player package that can't be used leaves no file behind.
- A sheet tells which letters it can't show also if a font on the computer turns out to be of no use,
  or only shows boxes, like one that macOS comes with.
- On Windows, a hub no longer keeps many large answers in memory for somebody who doesn't read them.

## [0.150.0] - 2026-12-29

### Added

- Your own books inside the app: choose the folder with your PDFs under "Your books…" in the settings, and the **i** beside a
  name opens the book at its page, with the name marked. You can turn pages, go to a printed page number, zoom and search.
- The list of books says which PDF was found for each, lets you correct that, and opens any PDF in the folder.
- The app works out how the pages of a file are numbered in print. Where it can't, or is wrong, you can correct it.
- Only this computer knows the folder. Nothing of the books goes into a campaign, an export, a player package or onto a hub.

### Fixed

- The plugins page no longer says for a moment that no plugins are installed while it is still reading them.

## [0.149.0] - 2026-12-28

### Added

- "Make a character of them…" at an opponent: a stat block becomes a character of the campaign that can come back, with its
  attributes, skills, implants, gear, spells and powers as far as the game data has them. The app says what is missing or
  comes to something else than the book prints, and the whole block is in the character's notes.

### Fixed

- Spirits and pets of a character for the game master only stay marked when that character is deleted.
- A copy on a hub can't be shared if the campaign it was sent from isn't where it was and isn't open, as the app then can't
  tell whether its character is for the game master only.
- Marking a character for the game master only also says which copies of its spirits and pets are still on a hub.
- A player package is checked before it is saved, and campaigns with long names can be packed.
- A player package with too much in it is refused before it takes up the memory.

## [0.148.0] - 2026-12-28

### Added

- **Player packages**: "Make a player package…" in a campaign makes one file with its name, edition, build method, house
  rules and the custom data that they use, and game data if you want. "Open a player package…" on the home screen makes a
  campaign of it. Nothing else of the campaign is ever in it, and opponents are left out of the game data.
- **Game master only**: a mark for characters that the players don't know of. They are listed on their own, aren't sent to
  a hub, aren't printed with the others, and don't join a fight with the whole group.
- A campaign remembers its build method, together with its house rules.
- Each campaign remembers which game data it uses.

### Changed

- "Use another file…" changes the game data of the open campaign. The others keep theirs.

## [0.147.0] - 2026-12-28

### Added

- The app remembers which `game_data.db` you chose, also after a restart. **Browse** loads the file at once, and **Use another file…**
  beside the green line changes it later. While the chosen file is gone, the one in the source folder is used.

### Documentation

- Guides for game masters and players, from making a campaign to the end of a session, and a page on where characters live: which copy
  counts, backups, and moving characters and computers. The site has a menu on every page.
- The setup guide covers starting, installing and updating the app. It, the README, the site and the hub's guide no longer send
  anybody to downloads, as there are none yet.

### Fixed

- `make extract-texts` finds more texts: those below a row of titles such as "Handl Accel Speed", and those whose heading
  names a group first, such as "Critter Bond: Lost". Run it again to have them.


## [0.146.1] - 2026-12-28

### Security

- Files for FoundryVTT and Roll20: the grade of an implant (SR6) and the specialization of a skill (SR5) could still
  carry HTML of someone else's character into the page of the virtual tabletop. Every file is now cleaned once it is
  complete. Write files from characters of others again.

## [0.146.0] - 2026-12-28

### Added

- Overdoses: the list of drugs says what the next dose does on top of what works already. In SR5 that is Stun damage by
  the Addiction Ratings of drugs that share an effect, against Body + Willpower (p. 415); in SR4 a box for as many doses
  as Body, a guideline (SR4A p. 257). On the play screen the player rolls, and says what damage comes of it.
- Another dose of a drug that works already can be taken, and taken back.
- SR4: how many doses an addict with tolerance would need, an optional rule (Arsenal p. 73), stands with the drug.

### Fixed

- Several doses of a drug bought together: its name is translated again, and printed sheets give the number only once.

## [0.145.0] - 2026-12-28

### Added

- A test against fear in SR4 and SR5, and one against Intimidation in SR5, that qualities can add to.
- Bonuses can take 10% off one kind of goods from a contact, let a skill use another attribute without what raises it,
  and say in a line what no number has. Such lines stand on the sheet and on the play screen.
- With the private corrections of the books: SR4 qualities of The Way of the Samurai with each of their choices, spirit
  pacts, immunity to one toxin or disease, sealed armor and feywear, Guts and fame in both editions (fame multiplies the
  pay of a day job), and the monthly income of SR5 day jobs and trust funds. Characters who have such a quality keep it as it was until they take it anew.

## [0.144.0] - 2026-12-28

### Added

- SR5: an art that an initiate enters brings one of its metamagics, rituals or enchantments along (Street Grimoire
  p. 139). The magic screen offers what can be learned with it, in play and for new characters whose table lets them
  initiate. Further metamagics take a grade or karma, further rituals and enchantments karma, as before.
  Characters who paid for a lesson of an art keep it as it was, and arts from Chummer files bring nothing more.

## [0.143.0] - 2026-12-28

### Added

- SR5: shapeshifters change their form on the play screen, and the game master can do it in the group's list. Dice
  pools, limits, condition monitors, Initiative, movement and weapons are those of the form; damage, Edge, money and
  belongings stay. The sheet's dice roller uses the same form and says which.
- SR5: the bite and the goring horns of a shapeshifter belong to the animal, its claws to both forms (Run Faster
  p. 102). What the game data marks for one form does nothing in the other. The sheet, the printed one too, lists what
  the animal fights with, with the animal's numbers.

### Fixed

- SR4 and SR5: weapons that come with a quality, such as goring horns, claws and fangs, were missing from the weapons
  of characters made here.
- SR5: a shapeshifter's speed as the animal was worked out with the attributes of the metahuman.

## [0.142.0] - 2026-12-28

### Added

- SR5: Apprentice, Enchanter, Explorer and Aware (Forbidden Arcana) can be chosen with a magic priority, when the table
  uses that book. Each has its Magic, its free skill group or skills, and learns only what its talent allows. Their
  qualities also open the magic screens in the other build methods and in play. What they get follows the game data.

### Fixed

- SR5: Chummer files with an Enchanter or an Apprentice came in as full magicians, and those with an Explorer or an
  Aware without a talent. They keep their own now, also when written back. Characters imported before have to be
  imported again, and those made here with karma and one of these qualities made anew, for their magic screens to open.
- SR5: an apprentice's kind of spell isn't offered as a kind of spirit any more.
- SR5: apprentices, enchanters and the aware have no astral Initiative, as only full magicians project (core p. 313).
  Explorers keep theirs.

### Changed

- SR5: another magic priority or talent takes back the free ratings of skills, as it did those of skill groups.

## [0.141.0] - 2026-12-28

### Added

- SR4: the Infected who live on Essence drain, lose and use it on the play screen. Magic above Essence and grade is
  lost and raised again with karma, and a boost takes two points, of which one comes back (core p. 294-298,
  Runner's Companion p. 77).

### Fixed

- SR4: the qualities of the Infected and of drakes bring their powers and weaknesses. None of them were given before.
  A character made earlier gets them with the next entry in its history.
- SR4 and SR5: nosferatu and mutaqua hold three times the natural maximum of Essence, and lose a point more rarely.
- SR4 and SR5: those who live on Essence can raise Magic as far as Essence and grade go. Beyond it the new point was
  paid for and gone at once.

### Security

- Names and notes in files for virtual tabletops can't begin an HTML tag any more. A character that came from someone
  else could have put a script into FoundryVTT. Files written before are best written again.

## [0.140.0] - 2026-12-28

### Added

- SR4 characters for FoundryVTT: "↓ Tabletop" writes a file for the module "sr4-chummer-import" of the system
  "shadowrun4e". The module and the system come to the same attributes, dice pools, weapons and armor, or the
  app says which number to enter there.

## [0.139.0] - 2026-12-28

### Added

- SR6 characters for FoundryVTT: "↓ Tabletop" writes an actor for the system "shadowrun6-eden", which "Import
  Data" there reads. The system's own calculations come to the same dice pools, ratings and monitors.

### Fixed

- SR6 files for the Roll20 sheet "Shadowrun6th-German" listed implanted devices for the Matrix twice.

## [0.138.0] - 2026-12-28

### Added

- SR6 characters for Roll20: "↓ Tabletop" writes a file for the sheet "Shadowrun Sixth World" or for
  "Shadowrun6th-German", which read different words. The app says what each leaves out.

### Fixed

- SR5 files for Roll20: the sheet "Shadowrun5thEdition" mixed up the order of a weapon's ranges.

## [0.137.0] - 2026-12-28

### Added

- SR5 characters for virtual tabletops: "↓ Tabletop" writes a file that the system "Shadowrun 5th Edition" of
  FoundryVTT and the Roll20 sheets "Shadowrun 5th Edition" and "Shadowrun 5th" import, with attributes, skills,
  dice pools, gear, weapons, vehicles, magic and contacts. The app says what they leave out. What each of them
  takes is in `docs/parity/virtual-tabletops.md`.

## [0.136.0] - 2026-12-28

### Added

- What your own books say about a thing, to read in the app: a small "i" beside qualities, skills, gear,
  weapons, vehicles, spells, powers, programs, actions and more opens it, while building and in play.
  `make extract-texts` reads the texts from your PDFs into a file on your computer and lists what it didn't
  find, see `docs/book-texts.md`. Without it you see the book and the page.
- The texts stay on your computer: they are in no character, campaign file, export, sheet or hub copy.
- `make game-data` makes `game_data.db` from scratch and `make rebuild-game-data` makes it anew, leaving the old file alone if something fails. `make game-data-status` shows which sources are missing, and `make copy-book-data` copies the private ones from another machine. `docs/setup.md` describes it all.

### Changed

- SR6 game data comes from your own books alone. Chummer's SR6 fork is no longer fetched or read, only `make check-sr6-book` still compares with it if `make chummer6e-data` fetched it. After updating, run `make extract-sr6-book` and `make rebuild-game-data`: the list of books needs entries that older files lack, and older game data still has a few entries of the fork.

### Fixed

- `make help` left out the targets with a digit in their name.

## [0.135.0] - 2026-12-28

### Added

- Game master: maneuvers of a team in SR5 and SR6. The team rolls or types its hits, and what the maneuver
  brings counts for those it concerns until the turn, round or pass is over. Failure and glitches count, too.
  The maneuvers come from your own books, and you can type one of your own in every edition.
- Game master: chases in SR4 and SR5, from the first turn until one side is gone. Vehicles of the characters
  bring their dice and numbers, others are typed. SR6 has no rules for chases.
- Modifiers of a place can be for some people only, and end by themselves.

## [0.134.0] - 2026-12-28

### Added

- Game master: a host with its IC, or a node in SR4, as part of the fight. IC has its Initiative, boxes and
  dice from the host, and shows what those inside roll against it.
- One of each kind, no more than the rating and one in each turn (SR5, SR6). Alerts, cutting the
  connection and restarting (SR4). Marks and convergence (SR5).
- The IC of the SR5 core rulebook is in the public data; that of other books can be entered from your own.

## [0.133.1] - 2026-12-28

### Fixed

- The message that the SR4 priority table is missing is one sentence that can be translated as a whole.

## [0.133.0] - 2026-12-28

### Added

- The game master can say what the place is like: light and weather, noise, background count and modifiers of their own. It changes the dice of everybody on the game master's and the play screen, each pool names the reason with its page, and it goes without a trace when it is taken away.
- How each one sees (low-light, thermographic, ultrasound, flare compensation and more) is read from what they have and can be changed, as can what doesn't affect them.
- SR5: the range of the next shot counts together with light and weather, of which only the worst counts.
- Barriers with their rating, damage and what shooting through them does.
- Perception is among the other tests of the SR4 and SR5 play screen.
- The tables on light and weather come from private files with your own book's values, see `docs/game-master.md`; without them there are modifiers of your own.

## [0.132.0] - 2026-12-27

### Added

- Opponents from the books for the game master: SR4, SR5 and SR6 stat blocks with attributes, dice of skills and gear, from the files that `make migrate` reads from your own books (none are in the repository). They can be changed, copied, put in a fight and saved for later, as can opponents of your own.
- Groups of opponents share one roll for Initiative and their Edge, lieutenants go before their group in SR4 and SR5, and the screen says when so many are lost that a group gives up.
- Characters of the campaign can be marked as on the other side, for prime runners.
- `personafix-migrate --sr5-corrections`: private corrections of the SR5 data and additions to it, as for SR4.

### Changed

- New opponents have one monitor in every edition, as grunts do. In SR6 they lose a die for each two boxes instead of three.

### Fixed

- The game master's screen stayed without the group if it was opened before the list of characters had been read.

## [0.131.0] - 2026-12-27

### Added

- A screen for the game master ("Game master…" in a campaign): the group side by side with monitors, attributes and tests, and a fight with initiative, passes and ties as each edition has them. Opponents are made up on the spot, damaged and removed; copies from a hub can take part and stay as they are. The fight is kept with the campaign. See `docs/game-master.md`.

## [0.130.0] - 2026-12-27

### Added

- SR4 characters by priorities (Runner's Companion p. 38-40): each category has an account of its own, with magicians, adepts, mystic adepts, technomancers and those who only have a knack. The table comes from your own book; `docs/sr4-priorities.md` says how to enter it. Until then the app says why the method isn't offered.

## [0.129.0] - 2026-12-27

### Added

- More optional rules for SR6, off until a table turns them on: bleeding after a heavy wound, a count of rounds until death once damage overflows, tests against addiction with a price for getting rid of it, and aspected magicians who spend a dram on drain or make preparations in batches.

## [0.128.0] - 2026-12-27

### Added

- Optional rules for Edge in SR6, off until a table turns them on: back with every scene, up to 3 for each test, a bank for the whole team, Edge as dice and dice as Edge, Edge of cheap qualities that doesn't last, and more Edge actions with a quality for debates.

## [0.127.0] - 2026-12-27

### Added

- Ten more optional rules for SR6, off until a table turns them on:
  - Strength instead of Agility in Close Combat, Strength that adds to melee damage, and Strength that holds down recoil
  - six Minor Actions at the start of a turn
  - a gland that adds to every other augmentation, and fast reflexes that disturb social and careful tests
  - armor that turns part of the Physical damage into Stun
  - healing by lifestyle, first aid by skill with implants, and bioware that doesn't make healing harder

### Fixed

- SR6: part of a point of Essence no longer makes first aid a hit harder. The example in the Companion (p. 145) counts it in the patient's favor.

## [0.126.0] - 2026-12-27

### Added

- Three more optional rules for SR6, off until a table turns them on:
  - The mundane can train for more augmentations. Each grade makes room for a point of Essence, which only what is put in later fills.
  - The mundane can awaken or emerge in play, with Magic or Resonance 0 and the maximum that their Essence allows.
  - Who loses the last of Magic or Resonance is mundane for good, without spells, powers, spirits, bonds and grades.

## [0.125.0] - 2026-12-27

### Added

- SR6 has house rules, too. All its optional rules are off until a table turns them on, for a campaign or for one character:
  - Another kind of mystic adept, who only has Sorcery, but whose power points grow with Magic.
  - National, corporate and criminal SINs as qualities of their own, each with its price to be rid of it.
  - Skills with any number of specializations, and a highest rank in play that the table chooses.
  - Working for the Man or for the people, which turns karma into nuyen and back.

### Changed

- `make extract-sr6-book` and `make migrate` have to run again for the kinds of SIN, which stand in the private additions.

## [0.124.0] - 2026-12-27

### Added

- SR5 reputation with factions: what a faction hears of the character changes its opinion, which makes its members friendlier or not. The points can be spent on a contact's Connection, a new contact, street cred, less notoriety or a service. They go into Chummer files and come back.
- SR5 play rolls social maneuvers with the dice they cost.
- SR4 and SR5 lifestyles can be bought for good, for a hundred months' rent. In SR4 single parts of an advanced lifestyle can be bought too; the rent is then that of the rest.
- SR4 lifestyles can be hotels, paid by the day, and say when they are better than a fake SIN, or none, allows.
- SR4 programs can be marked as pirated. They lose rating with the weeks of the calendar until they are patched.
- A house rule for SR4 lets weapons and vehicles take more mods than they have slots, at twice the price.

## [0.123.0] - 2026-12-27

### Added

- SR6 play knows the wild die: weapons and ammunition that bring one roll it by themselves, and any other roll can be given one. A hit with it counts three, a one on it cancels all fives.
- SR6 attacks on several targets, or with two kinds of attack, share their dice, with Anticipation if it is paid for.
- SR6 weapons can be held in the off hand, where they neither gain nor spend Edge.
- SR6 grapples: the dice for getting a hold, keeping it, hurting and bringing down, and for getting out of one.
- SR6 first aid and medkits: dice, threshold by Essence, and the boxes they heal.
- SR5 shows street cred with the Social limit, for tests where the character's reputation is known.

### Fixed

- SR6 critters move as far as the book prints, also when they swim or fly, not as far as people.
- An SR6 sprite's damage takes dice from its tests on the card of its technomancer too, and its own play screen calls its monitor by its name.

### Changed

- `make migrate` has to run again for weapons to bring their wild die.

## [0.122.0] - 2026-12-27

### Added

- SR6 sprites can be characters of their own, like spirits: made by themselves, or from a sprite that a technomancer has compiled. They have their level for skills and mental attributes, and the persona, initiative and Matrix monitor of their kind.
- An SR5 lifestyle can say where it is: city, district and part of the district. The app suggests those of the game data with their security rating; any other name can be written. They go into Chummer files and come back.

## [0.121.0] - 2026-12-27

### Added

- A weapon can be held in the off hand, in SR4 and SR5: two dice less, unless the character uses both hands alike.
- SR4 characters and critters have the maximum of Initiative that the books print. What raises Reaction or Intuition above the usual raises it too. Characters made before this keep having none.
- A body that a spirit possesses shows the portrait, the description and the looks of its vessel. What the vessel wrote about its past, its contacts and its reputation stay with it.
- The highest Essence, and using both hands alike, can be written by hand as a bonus in SR5.

### Fixed

- Only the best piece of worn armor counts for characters from before armor was kept as an item. SR5 added half of the others, SR4 all of them.
- The Edge of a true drake (SR4) can reach what the book says for all of them, whatever its metatype.
- An SR5 A.I. that is fragmented has a lower Essence.
- An SR4 rifle had no ranges, and half a range is rounded up.

## [0.120.0] - 2026-12-27

### Added

- Plugins can help while a character is being made, if they say that they want to: they have a tab in the builder, are told what is left to spend, and can propose gear, qualities and spells by the rules of creation. The player sees what the budget comes to and what would be wrong before saying yes.

## [0.119.0] - 2026-12-27

### Added

- Bonuses that the player writes, by themselves or on a thing, can bring qualities, powers of critters, metamagics, echoes and spells. These come and go with the bonus, also in play when it is changed or switched off.
- Plugins can propose to buy things, to take qualities, to learn spells and new skills, and damage or healing. They only name them: the app works out the price, checks the rules and shows what comes along before the player says yes. They are told which skills can be learned.

### Fixed

- When a bonus by hand is changed during character creation, a metamagic, echo or spell that it brought is replaced, too.

## [0.118.0] - 2026-12-27

### Added

- Notes on qualities, spells, powers and complex forms can be read and written on the character's page. They are printed on the sheets, go into Chummer files, and are only shared on a hub with the other notes.
- Chummer files of SR5 bring along, and get back, the spells and complex forms that are kept up with their Force and net hits, Matrix damage of all devices, and what each life module gave. Contacts keep the colour they have in Chummer in both editions.
- The editor tries spells, lifestyles, their qualities, and critters and spirits, too: what a spell costs in drain, what a home costs, and how a critter differs from somebody ordinary, or from how it was.
- A spell can be kept up by something else than the caster or a focus, such as a spirit.

### Fixed

- SR5: a stay in a hospital is no longer offered as a base for a lifestyle built from parts, where it only gave an error.
- A note from Chummer on a quality or power without an id of its own is found on the printed sheets.
- What the player writes about an item here is printed on the sheets, too, not only what came from Chummer.
- A Matrix damage that was repaired here is no longer written into the Chummer file again.
- "Unable to open database file" no longer appears now and then in a campaign with house rules while the page is loaded anew.

## [0.117.0] - 2026-12-27

### Added

- SR4: items, vehicles, a spell and a quality of five more books can be read from the user's own additions, each with its printed price, and the books can be switched on and off like the others.
- SR4: a focus can have a Karma price of its own instead of one by its Force.

### Fixed

- SR4: three wrong or missing prices in the data of the core rules, Arsenal and War! can be corrected the same way.

## [0.116.0] - 2026-12-27

### Added

- SR6: every spell and ritual says in play what is rolled against it and what its net hits do. What holds for all combat spells comes from the rules (core p. 132), the rest from the user's own data.
- SR6: where a character lives is remembered in play, with what the parts of the home do (Companion p. 178-189). Parts can bring a quality of their own, which then can't be taken twice.
- SR6: spells and homes whose data says nothing about what they do are listed as not applied, with the page to read.

## [0.115.0] - 2026-12-27

### Added

- SR5: a tradition of the player's own chooses a spirit for each kind of spell (core p. 279).
- SR5: reagents, foci and their formulae can say which tradition they are for. Reagents of another tradition count half in play (core p. 316).
- The powers Innate Spell and Adept Spell ask which spell it is, and the character gets it. SR4 spell formulae can name their spell.
- Critters say in the builder and in play what a power of theirs is for, when their entry leaves it open. Innate spells named in the entry are known at once.
- Quickening: a spell that is kept up can be made to sustain itself for karma, SR5 up to its Force (core p. 326), SR4 its Force and up to as much again (SR4A p. 198). It takes no dice, shows its dice against dispelling, and the karma is gone when it ends.
- SR5: alchemical preparations are made in play, with trigger, reagents as the limit, drain and Potency; they fade by the hour and can be set off (core p. 304-306).
- SR4 and SR5: initiates who learned it plan ally spirits in play, with their Force, forms, powers, skills and spells and the karma for them, and add to them later (Street Magic p. 103-105, Street Grimoire p. 200-202). Allies don't count among the bound spirits.
- SR4: no more metamagics can be learned than Magic and the initiate grade together (Street Magic p. 52).
- SR4: contacts can be suggested from additions to the user's own game data, which corrections can now add entries to.

### Fixed

- What costs no karma can also be written down with a karma debt.
- A preparation no longer offers to be kept up by the caster like a spell.

## [0.114.0] - 2026-12-27

### Added

- Selling in play proposes a price from the list price. SR5: to a contact by Loyalty, or to a buyer by net hits (core p. 418-419). SR6: through a contact, by hits, Loyalty and heat, with what it does to heat and reputation (core p. 246, Companion p. 194).
- Buying in play can cost more than the list price. SR5: money for dice, with the delivery time (core p. 418). SR6: for heat, for what a contact can't reach, and for getting it within the hour (Companion p. 194-195). These are only proposals: everything can still be bought and sold at any price.

## [0.113.0] - 2026-12-27

### Added

- SR6: a contact can be helped to more Connection, for karma, nuyen and weeks, and owes favours for it (Companion p. 162).
- SR6: groups are asked for favours by their Loyalty, and the app says what they want every month in nuyen and days. Paying is one button, and so is a month in which it wasn't done (Companion p. 175-176).
- SR6: heat that reaches a multiple of 10 with one faction adds 1 with the other factions the character has a score with (Companion p. 191). It can be switched off, and nothing changes for heat from before this version.

### Changed

- SR6: groups no longer show a balance of favours. What was written down stays in the file.

## [0.112.0] - 2026-12-27

### Added
- Addiction in play. Taking a drug starts its clock: SR5 says from the calendar when an Addiction Test is due and how the threshold falls in weeks without (core p. 414-415). In SR4 the gamemaster says when (SR4A p. 256-257). Anything else that is addictive, such as hot-sim, can be entered by hand.
- A failed test brings the addiction, or makes it a level worse, without karma. SR5: at the worst level it takes a point of Body or Willpower and of its maximum. It can all be taken back, and so can a drug taken by mistake.
- Cravings with their dice, and withdrawal: in SR5 it takes dice from every test with Physical or Mental attributes until the next dose, weapons, vehicles, Matrix and combat actions included (core p. 77-78). After enough weeks without there is a test for buying the addiction off (p. 415).
- SR5: a severe addiction takes 2 dice from Social skills at all times (core p. 78).
- The drug list describes bonuses to skills, damage that is ignored, and thresholds of drugs without a rating.
- SR4 drugs can have effects and thresholds, for those who enter them in their own corrections. Without them the gamemaster sets the threshold.
- The time a new knowledge skill takes, next to its price.

## [0.111.0] - 2026-12-27

### Added
- How long learning takes, next to its price: SR5 (core p. 103-107, 252, 299), SR6 (core p. 68, 131) and the tests of SR4 (SR4A p. 182, 240, 270). Where a book gives no time, it says so.
- The calendar takes down finished runs. From then on the character shows what was learned since the last one, in SR5 how long that takes at least, and where it is more than the book lets anyone learn between two runs. These are notes; nothing is refused.
- SR6 contacts can be asked for favours. With a calendar they are counted by month against Loyalty, and bought ones by week (Companion p. 173-174).

### Changed
- SR6 groups no longer sell favours for karma or nuyen: what a group does goes by Loyalty (Companion p. 176).

## [0.110.0] - 2026-12-27

### Added
- SR5 Infected who live on Essence drain it, lose it over time or for good, and put it into attributes for 12 hours (core p. 396-397 and 401). Up to twice the natural maximum fits, less what is gone for good.
- Their Magic is no higher than Essence and the grade of initiation. Points above that are out of reach until they are reconnected: with karma, with a geas, or by draining beyond the normal (Run Faster p. 141).

## [0.109.0] - 2026-12-27

### Added
- The SR5 Matrix in play: noise with everything that reduces it, the Overwatch Score with its 2D6 every 15 minutes, and marks on both sides (core p. 230-232, 236). Noise takes dice from actions but not from defenses, and Full Matrix Defense adds to defenses only.
- Technomancers without a device see their Matrix tests, with the attributes of the living persona.
- SR5 consoles divide their rating between Sharing and noise reduction, and each drone says which console it is slaved to (core p. 267).
- Drones roll their own Initiative in SR4 and SR5, and vehicles take Matrix damage.
- Smartsoft gives a drone a die with a wireless smartgun (Rigger 5.0 p. 127).
- Four more ways to spend Edge in SR5: Miracle Shot, Lucky Duck, Sixth Sense and Lucky Cover (Run & Gun p. 126).

### Changed
- An SR5 drone that runs autosofts of its own gets none from a console (core p. 267). Stop its own to use those of the console.
- Wounds of the rigger count when driving, steering or shooting with a vehicle in play. Noise counts only from afar.
- SR4 commlinks: System counts no higher than Response, and upgrades add at most 2 to what the device had (SR4A p. 222). What was bought stays, with a note.

### Fixed
- SR5 interrupts of the Matrix show the limit of the device in use.

## [0.108.0] - 2026-12-27

### Added
- SR5 actions in play: interrupts take their cost from the Initiative Score, and only if enough of it is left. Full Defense, Block, Parry and Dodge add their dice to the next defense or to all of the turn. The last action can be taken back, and a plain −5 or −10 covers what isn't listed.
- The other combat actions with their tests, by weapon. Martial arts actions say which technique they need; without it, a point of Edge allows one in a turn (Run & Gun p. 126).

## [0.107.0] - 2026-12-27

### Added
- What Edge does in SR4 and SR5: more dice before or after a roll, with sixes rolled again; misses once more; a glitch made harmless; going first; one more pass (SR4) or Blitz (SR5); Dead Man's Trigger. Each use takes a point, and no roll gets two.
- Edge can be burned in SR4 and SR5, and burned Edge can be taken back in the accounts, for SR6 too.

### Fixed
- SR4 glitches: half the dice showing ones are enough (SR4A p. 62). The app wanted more than half, as in SR5.
- SR5 and SR6 Initiative dice are added up in the list of rolls. They were counted as hits and glitches.
- The Edge button of the dice roller on the sheet rolls sixes again in SR4 and SR5.

## [0.106.0] - 2026-12-27

### Added
- SR6 statuses in play (core p. 51-53, Firing Squad p. 106): choose them from a list, with their level or number. They change dice, the Initiative Score (also one that was rolled before), Defense and Attack Ratings, Edge and movement, and those that cancel each other do so.
- What depends on the situation, such as whether a test takes sight, is asked below each test and weapon.
- Burning, acid and poison: resist them at the end of the round and take what is left; poison gets weaker by itself.
- How far an SR6 character gets with a Move and a Sprint.
- Printed sheets show statuses that are on, with their level.

## [0.105.0] - 2026-12-27

### Added
- The equipment packs of the Companion are kits for SR6 characters, read from your own PDF: whole characters,
  weapons with their accessories and rounds, armor, sensors, identities, augmentations, armed vehicles and
  drones, consoles and autosofts.
- A kit says what it lacks, what the rules make different, and when the book's price isn't what its parts cost.
- Vehicles with a Pilot take autosofts, not only drones.

### Fixed
- Plain rounds could not be bought for SR6: the shop insisted on a special type.
- A weapon whose places are taken by built-in accessories takes spare clips and holsters again.

## [0.104.0] - 2026-12-27

### Added
- What the three city chapters of the SR6 core book sell: street weapons, vehicles, drones, clothes, tents and
  other gear, 36 entries read from your own PDFs. Something without a printed price asks for one.
- A part can cost a share of what it goes on, together with everything in it.
- Vehicles that move in two ways show the numbers of the other in brackets, and those without a pilot or
  sensor no longer show a 0.

### Fixed
- Armor that goes on other armor, such as the helmet of a full suit, can be added in the SR6 shop.

## [0.103.0] - 2026-12-27

### Added
- The city chapters of the Hong Kong, Berlin and Seattle printings of the SR6 core book are books of their
  own, so a table can play without any of them. Their 31 qualities are read from your own PDFs; a printing
  you don't have is left out.
- SR6 qualities can bring a contact, a knowledge skill or a language, which cost nothing and go with the
  quality, also on a life path and in play.
- They can raise the Connection of one of your contacts, change an attribute for good without passing its
  maximum, add to what every month of a lifestyle costs, and make sustained spells take more dice.

## [0.102.0] - 2026-12-27

### Added
- Tactical networks for SR6, read from your own Firing Squad: 3 devices and the 9 apps that run on them.
  While someone is linked, weapons with a smartgun, noise, the Firewall of a cyberjack or console and tests
  change by themselves, and the rest is shown with what it is about. The Matrix card has the switch.
- A network never replaces your commlink or cyberjack unless you pick it, and no one is linked to two.

### Fixed
- A use of Edge that a technique makes cheaper can still be paid in full, for when the technique's
  condition isn't met.

## [0.101.0] - 2026-12-27

### Added
- Martial arts for SR6, read from your own Firing Squad: 33 styles, each with the technique that comes with
  it, and 40 techniques. They cost karma and nuyen, while a character is made and in play.
- A style teaches the techniques of its categories and those that go with any. One that needs another first
  says so, and none is paid for twice.
- Techniques change damage without a weapon or with one kind of weapon, make uses of Edge cheaper or free on
  the play screen, and are shown with the attacks, defense and other tests they are about.
- The quality of the Companion that makes martial arts cheaper does so.

### Changed
- Life Path stops saying that a martial art isn't bought once it is.

## [0.100.0] - 2026-12-27

### Added
- Weapon modifications and accessories of Firing Squad for SR6, read from your own PDF: slots by type of
  weapon, stocks, barrels, grips, underbarrel weapons, security options, melee modifications, grenade
  modifications, larger magazines, bayonets, sights and slings.
- Parts of a weapon change its attack ratings at each range, damage, kind of damage, reach, recoil and
  magazine. Those with settings can be set on the play screen, and the numbers follow.
- A weapon says when the book gives no number of slots for it, and why a part doesn't go on it.

### Changed
- Parts that a weapon is sold with are now real parts, not only reminders. The printed numbers count
  them already, so they stay as they are.

### Fixed
- Three labels were missing from the translations.

## [0.99.0] - 2026-12-27

### Added
- What Firing Squad adds to SR6 characters: its qualities, more codes for an existing one, four quality
  paths, and its Edge actions and boosts with their cost. Only for tables that use the book.
- Books and your own additions can offer more choices for a quality of another book
  (`qualities/options`).
- The list of what Edge buys can be searched, and names the book of each use.

### Fixed
- A step of a Companion quality path brought a quality without asking what it is for.

## [0.98.0] - 2026-12-27

### Added
- Firing Squad as a third SR6 book, read from your own PDF (`make extract-sr6-book`): weapons, grenades,
  ammunition, armor and armor modifications. It is optional, both the PDF and the book: a table that
  doesn't use it isn't offered anything from it.
- Social Rating on the SR6 sheet, from Charisma and what is worn, for tables that use Firing Squad.
- Ammunition with another attack rating at each range, weapons that do one kind of damage or another,
  weapons whose damage is a range, and batteries for those that need them.
- Reminders in play for weapons with a wild die, armor that takes damage off every hit, and heavy armor that
  slows its wearer.

### Changed
- SR6 grenade launchers take every grenade, also those of other books.

## [0.97.0] - 2026-12-27

### Added
- SR4 Ways of adepts: only the powers a Way favors get cheaper, one for every two points of Magic. A Way that
  takes over the list of another asks which. The lists come from your own books
  (`vendor/sr4-book/corrections/`); without them the player decides, as before.

### Fixed
- The list of recent campaigns says when it can't be read or written, and no longer replaces a file it
  couldn't read.
- The builder no longer asks to add a metatype's qualities by hand; it has added them since 0.63.
- `make check-sr6-book` no longer reports differences for the qualities of the Infected.
- `docs/parity/coverage.md` tells what other parts of the app read from what nobody uses, and counts the
  app's SR6 entries instead of the fork's.

## [0.96.0] - 2026-12-27

### Added
- SR4 shows the tests it has without a skill: surprise, and resisting spells, toxins, diseases and
  addiction, each with SR4's own attributes.
- The play screen of SR4 and SR5 lists the tests made without a skill. Wounds take no dice from
  resisting damage, nor in SR4 from any resistance.
- SR4 armor against fire, cold, electricity and acid.
- Qualities can bring money every month, in SR4 and SR5; play has a button to receive it. SR4 trust funds
  pay for a lifestyle, and SR4 qualities can bring a contact.
- `make migrate` applies corrections of the SR4 data from `vendor/sr4-book/corrections/`, for what your own
  books say and the data only has in words (see `docs/parity/effects-sr4.md`). A correction that no longer
  fits the data stops it with a message.

## [0.95.0] - 2026-12-27

### Added
- What the data requires, rules out or limits now counts for everything that is bought or learned, not
  only for qualities: ware, gear, spells, adept powers, enhancements, metamagics, arts, echoes, complex
  forms, mentor spirits, traditions, programs and powers of critters, in SR4 and SR5. The lists and the
  shop say why something can't be had, and play refuses it. What a character has already stays.
- House rule "Anything can be taken, whatever it needs, rules out or how often" for tables that decide
  this themselves.

### Fixed
- Conditions about martial arts, techniques, gear, kinds of spells and ware inside other ware are
  checked instead of passed over.

## [0.94.1] - 2026-12-27

### Fixed
- SR6 weapons can do more damage from some Strength on, and accessories can lower the Strength a weapon
  takes. With data extracted again from your own books, this and the higher lifestyle costs of one gland,
  three reminders and one built-in device come out as the core rulebook has them.

## [0.94.0] - 2026-12-27

### Added
- SR5 shapeshifters have attributes for both forms, each with its own limits. Points bought when making
  one count for both; in play each form is raised by itself. The sheet, on screen and in print, shows the
  animal's attributes, condition monitors, initiative and limits beside the metahuman's.
- `.chum5` files of shapeshifters are read and written with the right form's attributes. Characters saved
  before keep the one set they have.

### Fixed
- New SR5 shapeshifters have an Edge of 1 to 5, whatever their metahuman form.

## [0.93.0] - 2026-12-27

### Added
- SR5 aspected magicians, in all four ways of making a character: one of Sorcery, Conjuring and Enchanting.
  Magic and a free skill group come with the priority; with karma, the quality asks for the group. Skills
  and spells of the other two can't be learned. They keep their group through `.chum5` files.

### Fixed
- Only full magicians have an initiative for astral projection, in SR4 and SR5; adepts, mystic adepts and
  aspected magicians don't project.

## [0.92.2] - 2026-12-27

### Fixed
- Characters that are Awakened by nature have their Magic: the Infected, metasapients, shapeshifters and
  drakes in SR5 and SR4. It starts at 1 (2 for an SR4 free spirit), is raised with points or karma, and is
  replaced by an SR5 magic priority. It doesn't make them magicians: no magical skills beyond those their
  powers open, no initiation, no foci, no astral projection. SR4's Astral Sight and knacks give a Magic of
  1 that can't be raised.
- SR5 characters can't have Magic that nothing gives them, or natural Magic together with Resonance.

## [0.92.1] - 2026-12-27

### Fixed
- SR5 Damage Compensators work: as many boxes of damage as their rating take no dice, on both monitors
  together and where that helps most. Before, the sheet only said that this wasn't supported. A bonus made
  by hand can do the same.
- `make extract-sr6-book` and `make check-sr6-book` look for the SR6 PDFs in `vendor/6e-books/`, or in
  the folder given with `--books`.

## [0.92.0] - 2026-12-26

### Added
- Online hubs, for groups that want them: a small server (`personafix-hub`) that a group runs for itself.
  Players join with an invitation, send characters after seeing exactly what goes out, and decide whether
  the game master alone or the whole group may read them. Notes, description and portrait only go along
  if chosen. Without a hub the app never uses the network. See `docs/hub.md`.
- Characters can be deleted from a campaign, with everything about them and their copies on hubs.

### Known limits
- Whoever runs the server can read what is sent to it, and a game master can act as one of the players on
  the hub.
- Tried on Linux only. The server programs for Windows and macOS are built with the next release.

## [0.91.0] - 2026-12-26

### Added
- French, Japanese, Brazilian Portuguese and Simplified Chinese for all of the app and the character
  sheets. As in German, the names of most SR6 things, some texts of the game data and technical
  errors stay English. Chummer has no Portuguese or Chinese names for SR4.
- PDF sheets in Japanese and Chinese use a font of the computer; the app says which one to install if
  there is none.

### Changed
- German: a contact that costs nothing is "Kostenlos".

## [0.90.0] - 2026-12-26

### Added
- German for all of the app: creation, play, shops, magic, the Matrix, people, SR6, house rules, the
  data editor, plugins and character sheets. SR6 has no translated names for its game data, so those
  stay English, except for skills, metatypes and build methods. Some technical errors and texts of
  the game data are in English too.

### Changed
- Boxes on PDF sheets take two columns for long words, in every language.
- Plugin panels get English whatever the language of the app is.
- "1 point" and the like are said right for one.

## [0.89.0] - 2026-12-26

### Added
- The app can be in other languages, chosen in the settings. German has the home screen, the
  qualities, most messages and the character sheets so far; the rest still shows in English.
- Names of game things in German, French, Japanese, Brazilian Portuguese and Chinese, as far as the
  Chummer files on your computer have them. Run `make migrate` again to get them.
- What is stored and exported stays English, so characters can be shared between languages.
- `docs/translations.md` says how to add texts and languages, with tools that find what is missing.

### Fixed
- Lists such as the metatypes could be those of the house rules chosen before.

## [0.88.0] - 2026-12-26

### Added
- The rest of the options of Chummer's settings, as house rules: skill groups, mystic adepts, foci,
  spirits, martial arts, recoil, damaged armor, loads, drones, programs, enemies and more.
- SR5: weight that is carried, astral initiative, and spells and forms that are kept up. SR4: stacked
  foci and modernized vehicles, among others.
- Imported characters get the rules of their Chummer settings file; the app asks where it is.
- Build methods bring their books and custom data.
- Kits for characters in play.

### Changed
- New SR5 characters start with the books of their build method, which is the core book for the
  standard ones. "All books" in the house rules brings the others back. Characters that are there
  already keep their books.
- SR5: new characters don't initiate or submerge unless the house rules say so; heavy loads lower the
  Physical limit; armor of drones stops at Body and Armor; power points cost karma in play.
- SR4: programs come with copy protection and registration. Magic limits the Force of spirits.
- Stacked foci have no more than Force 6 together.

### Fixed
- Custom data folders that are added together share one limit of work.

## [0.87.0] - 2026-12-26

### Added
- "Game data": look through everything the app knows, with what it does in plain words and what the
  app leaves to you.
- Make and change entries of the game data in folders of your own, with checks while typing. Try one
  on a character before it is saved. Send a folder to others as one file.
- Things a character owns can have a name, notes, a price and a bonus of their own.
- Bonuses by hand, for whatever your table agrees on.
- Names, notes and made-up bonuses are read from Chummer files and written back.

## [0.86.0] - 2026-12-26

### Added
- Plugins, from a folder or a zip file. They bring sheets, custom data, and panels on the character.
  You see what a plugin wants before it is installed, and switch it on for each campaign.
- A plugin's code runs as WebAssembly without access to files or the network. It can propose karma,
  nuyen, runs, calendar notes and raises, which only happen when you say yes.
- `docs/plugins.md` tells how to make one, and `plugins/` has two samples.

## [0.85.0] - 2026-12-26

### Added
- Critters, spirits and sprites as characters, in SR4 and SR5 from the whole list, in SR6 those the
  books describe. They come with their powers, skills, weapons and movement, and can belong to
  another character.
- A.I.s with Depth, programs, a home node and their own monitors.
- SR4: cyberzombies, mutated animals, and spirits in things. Spirits can possess another character.
- SR6: racial powers of metasapients give dice, armor, weapons or reminders.
- Chummer files of critters are read by the rules for critters.

## [0.84.1] - 2026-12-26

### Security
- A folder with custom data that is made to cause trouble can no longer crash the app or keep it
  busy without end. Folders have limits on elements, filters, patterns and work, and those added
  together share one limit on files and size.

## [0.84.0] - 2026-12-26

### Added
- Character sheets for SR4, SR5 and SR6: full and short sheets, a summary for the game master,
  dossier, vehicles, commlinks, condition monitors and more, for one or several characters. With
  preview, paper size and choice of sections; saved as PDF, HTML or text.
- Your own sheets, in a simple text format (`docs/own-sheets.md`).
- Portraits of characters and contacts, and details such as age, looks and background.
- SR4 characters are saved as `.chum` files for Chummer. What the formats lose is in
  `docs/chummer-files.md`.

### Changed
- "Print" opens the sheet as a PDF in the computer's own viewer.

### Fixed
- `.chum5` files keep more of a character, such as notes, details and portraits.

## [0.83.0] - 2026-12-26

### Added
- House rules: named sets of rules for each edition, for a campaign or one character: prices,
  limits, creation, augmentations and combat. A character keeps its own copy.
- Choose which books count. What a character has from another book stays and is marked.
- Custom data: folders in the formats of both Chummers, or JSON files, also for SR6. They are
  checked first and never change the game data itself.
- Kits: add a whole kit to a new character, or save what a character has as one.

### Fixed
- SR5: new characters can't have Betaware, Deltaware or Gammaware, nor skill groups or knowledge
  skills above 6, unless a house rule allows it.
- SR5: skull and torso count for qualities that depend on the number of cyberlimbs.

## [0.82.0] - 2026-12-25

### Added
- SR6: levels of play for every way to make a character: street, low-level, prime and elite.
- SR6: Object Resistance is picked from a list. The formula of a focus is bought, or marked as
  owned, before the focus can be made.
- SR6: dumpshock, being dazed and high spam keep Edge from being gained or spent.
- SR6: the Infected have allergies and hunger as states, dice for their powers, boosts from Essence,
  and what the virus does to augmentations that were there before.
- SR6: about 75 items and spells say what they do, most of them as reminders in play.

### Changed
- SR6: "Qualities in Play" is now "Powers", and its notes are reminders where they matter.

### Fixed
- SR6: explosives were missing from the shop, and focus formulas couldn't be bought.

## [0.81.0] - 2026-12-25

### Added
- Contacts have all their fields, are priced and limited as each edition says, and can be made,
  changed, improved and lost in play. Contacts that come with a quality come and go with it.
- Lifestyles are built from their parts in all three editions, rebuilt later, and paid by the month.
- Reputation: street cred, notoriety, public awareness and astral reputation in SR4 and SR5;
  reputation, heat and favours in SR6. Some steps of quality paths depend on Heat or change it.
- A calendar, and accounts of all karma and nuyen with what was left after each entry. The last
  entry can be taken back; nothing is deleted from the history.
- Chummer files bring and take along contacts, lifestyles, calendar and expenses.

### Changed
- SR6: the Infected pay 30% more for lifestyles.
- Characters imported from Chummer have their expenses one by one instead of one sum. Those
  imported earlier keep the sum: import them again for the right street cred.

### Fixed
- SR6: Charisma doesn't limit the Connection of a group.

## [0.80.1] - 2026-12-25

### Fixed
- SR6: losing a quality, or a step of a quality path, no longer gives Essence back.
- SR6: the Infected who live on Essence no longer get more of it from qualities that make room for
  augmentations.
- SR6 Point Buy: an adept awakened by an infection has the power points for its Magic.
- SR6: a species' own traits no longer change limits that are printed with them counted in (gnome,
  nartaki), and each variation of the nartaki has its own number of arms.

## [0.80.0] - 2026-12-25

### Added
- SR6 qualities know who may have them: what they need, what they exclude, and which augmentations
  they don't allow. This counts for new characters and in play.
- Metagenic qualities, collectives of changelings and the Infected, with their highest attributes,
  powers, natural weapons, and Essence that is drained and lost.
- The steps of quality paths can be taken in play. One can start in a life path.
- Metasapients have the Magic of their species.
- `vendor/sr6-book/corrections/sr6arts-effects.json` holds the data for this.

### Known gaps
- SR6 martial arts: their rules are in *Firing Squad*, not in the books the app reads.

## [0.79.0] - 2026-12-25

### Added
- Three more ways to create an SR6 character, chosen when it is started: Sum-to-Ten, Point Buy and
  Life Path with all its modules (Companion p. 27-50).
- `vendor/sr6-book/corrections/sr6create-effects.json` has what they need. Without it only the
  priority system and Sum-to-Ten are offered.

### Fixed
- SR6: raising a language costs 2 karma for each level after the first, not 3 (Companion p. 31, for
  all characters). Karma that was already spent in play stays as it was logged.

## [0.78.0] - 2026-12-25

### Added
- SR6 qualities do what the book says. So do the implants, gear, drugs, powers, mentors, metamagics
  and ammunition that only pointed to a page: they change numbers and prices, or show up in play.
- Play mode for SR6 has every test on one card, with switches for dice that depend on the situation,
  buttons for Edge and reminders. States such as being ill or exposed to an allergen are switched on
  and saved.
- Qualities ask for what they need: a kind, a skill, an attribute, a substance.
- `vendor/sr6-book/corrections/sr6traits-effects.json` says what they do.

### Changed
- The effects count for characters made before, so their numbers can change. Allergies and similar
  qualities whose kind can't be told from the price say so, and have to be added again.

## [0.77.0] - 2026-12-25

### Added
- SR6 Edge in play: gaining it with the limits of a round and of a confrontation, what it can be
  spent on, and burning it.
- SR6 programs and echoes apply in full. Drones run their own programs, and a complex form can stand
  in for an autosoft.
- SR6 reagents can be spent, foci can be made by enchanting, ritual foci count, and spirits take
  damage.
- Tests with a single cyberlimb.
- `vendor/sr6-book/corrections/sr6net-effects.json` has what Edge can be spent on, and the rest of
  what programs do.

### Changed
- SR6 dice pools with Agility or Strength use the lowest value of all limbs (core p. 288). Characters
  with a weak cyberlimb roll fewer dice, unless one limb does the test alone.
- An autosoft's rating isn't limited by the drone's Pilot any more; the book has no such rule.
- Importing a Chummer file into an SR6 campaign says why that can't be done.

## [0.76.2] - 2026-12-25

### Fixed
- SR6: a grade of initiation or submersion that is lost because Magic or Resonance fell has to be
  bought again. It came back free when the attribute rose. Characters that lost one this way show a
  lower grade now, and the metamagic or echo of that grade rests until then.

## [0.76.1] - 2026-12-25

### Fixed
- SR6 decks, consoles, programs, control rigs, drones, autosofts and foci bought with an earlier
  version work without buying them again. What they do is filled in from the game data when the
  character is opened; prices and choices stay.
- `make extract-sr6-book` ended with an error in 0.75.0 because of three notes in the corrections.

## [0.76.0] - 2026-12-25

### Added
- SR6 Matrix: combine commlinks, cyberjacks, decks and consoles, swap attributes, run programs, and
  roll Matrix actions with noise and Overwatch Score.
- SR6 technomancers: living persona, complex forms with fading, sprites, submersion and echoes.
- SR6 rigging: control rigs, rigger command consoles, slaved drones, autosofts, and driving by remote
  or jumped in.
- `vendor/sr6-book/corrections/sr6matrix-effects.json` holds the Matrix actions and what programs,
  forms, echoes and sprites do.

### Changed
- SR6 decks, consoles, programs, control rigs, drones and autosofts bought before this version have to
  be bought again to get their numbers.

### Not applied yet
- Three echoes, parts of eight programs, and programs that a drone runs on its own. The app names them.

## [0.75.0] - 2026-12-25

### Added
- SR6 magic for magicians, aspected magicians, adepts and mystic adepts: traditions, spells and
  rituals with drain, adept powers, mentor spirits, foci, spirits, preparations, and initiation with
  metamagics.
- Play view for SR6 magic: cast, sustain, summon, prepare, and resist drain.
- `vendor/sr6-book/corrections/sr6magic-effects.json` says what powers, foci, mentors and spirits do.

### Not applied yet
- What spells do, some drawbacks of mentor spirits, and effects on Edge. The sheet names them.
- Damage of spirits, and the finished focus when one is made.

## [0.74.0] - 2026-12-25

### Added
- SR6 gear at creation and in play: weapons with accessories, firing modes and ammunition, armor and
  Defense Rating, augmentations with Essence and grades, cyberlimbs, drugs, vehicles and drones,
  lifestyles, identities and licences.
- SR6 Edge and vehicle damage stay with the character.
- `make extract-sr6-book` applies `vendor/sr6-book/corrections/gear-effects.json`, which says what
  gear does. Without it the sheet warns. See `docs/parity/sr6-data.md`.

### Changed
- A new SR6 character can't keep more than 5,000 nuyen: spend the rest.

### Fixed
- Damage clicked while something else was being saved no longer disappears.

### Not applied yet
- Some effects that only the book's text describes; the sheet names them with the page.
- Matrix numbers of commlinks and decks, rigging, and the effects of foci.

## [0.73.0] - 2026-12-25

### Added
- Speeds for walking, running, sprinting, swimming and flying.
- Critter powers of the Infected, shapeshifters, free spirits and drug takers, with a choice where
  there is one.
- Qualities that switch off, grant or pay for others; limits on spells and metamagics; a price for
  metamagics and echoes learned without a new grade; Greyware's loss of Magic; small SR5 bonuses.
- SR4 asks before raising one skill breaks its group.
- The Chummer5a export contains parts of items, bonuses, life modules and damage.

### Fixed
- Damage and spent Edge stay with the character when you leave the play view (SR6 Edge doesn't yet).
- A crafted character file could hang the app with a huge number of qualities.
- SR4 characters can no longer be exported as SR5 files.
- The browser test cleans up after itself.

## [0.72.0] - 2026-12-25

### Added
- SR6 characters: priorities, metatypes, attributes with adjustment points, skills, Magic or
  Resonance (aspected magicians included), qualities, knowledge, contacts and customization karma.
  They can be saved, reopened, printed, played and advanced with karma. This needs game data made
  from your own books, see `docs/parity/sr6-data.md`.

### Not available for SR6 yet
- Gear, augmentations, vehicles, spells, powers, complex forms, initiation and the Matrix. Only
  5,000 nuyen are kept after creation.
- Metagenic and Infected qualities, quality paths, and qualities without a fixed price.
- Import from and export to Chummer.

## [0.71.0] - 2026-12-25

### Added
- SR6 game data can be read from your own books. Put the PDFs of the core rulebook (Hong Kong
  printing) and the Sixth World Companion in `vendor/`, then run `make extract-sr6-book` and
  `make migrate`. The data stays on your machine and isn't part of this repository.
  For another machine, copy the folder `vendor/sr6-book/` yourself: it holds corrections made by
  hand that the PDFs don't give.
- `docs/parity/sr6-data.md` describes the fields.

SR6 characters can't be created yet.

## [0.70.0] - 2026-12-25

### Added
- Commlinks, decks and consoles with their Matrix numbers, programs, initiative, damage and dice.
  SR5 decks can swap their attributes, and be overclocked.
- Drugs can be bought, taken and wear off, with their effects on the sheet. SR5 drugs can be made
  from components.
- Every grade of cyberware and bioware, with qualities that limit grades or change Essence, sides
  and pairs, modular limbs, and SR4 suites.
- Availability is shown in the shop, and checked against the limit for new characters, with
  restricted gear and discounts from the black market and dealers.
- In play, ratings and grades can be improved and items moved or left at home.
- Vehicle weapons count their accessories and ammunition, and paired weapons their bonus.

### Fixed
- The shop hid the second of two items with one name.

### Known gaps
- Availability, Essence, Magic, Resonance and Matrix bonuses match the saves, apart from the files
  named in the tests. Saves hold no Matrix totals or drugs, so those rest on worked examples.
- The data has no effects for SR4 drugs. Greyware's Magic loss is only noted.
- Implants and gear that a quality brings (`addware`, `addgear`) have to be added by hand.
- The price of a home-made drug is multiplied by its grade, as the data says; Chummer doesn't.
- The export for Chummer5a writes gear without its bonuses.

## [0.69.0] - 2026-12-25

### Added
- Technomancers for SR4 and SR5, while building, in play, on the sheet, in print, read from both
  editions' files and written to Chummer5a files: streams, paragons, complex forms, sprites,
  submersion and echoes.
- The living persona with its Matrix attributes and initiative, and fading for the chosen level.
- RES can be raised with karma.

### Fixed
- A grade of initiation or submersion above MAG or RES was allowed, and raised the attribute for
  free. It is refused now, and so is a wrong price. Characters that already did it keep their value.

### Known gaps
- Complex forms, sprites, echoes, grades and RES match all 7 saved technomancers. Persona totals,
  fading, Matrix initiative and paragons aren't in the saves and rest on worked examples.
- Matrix damage uses the Stun track, where Chummer has one of its own.
- SR4 options on complex forms are only noted on import, and limits on echoes aren't enforced.

## [0.68.0] - 2026-12-25

### Added
- Skills, skill groups, knowledge skills and specializations can be learned and raised in play.
- Martial arts: styles with their techniques or advantages, and SR4 maneuvers, while building, in
  play, on the sheet, in print, and read from both editions' files.
- Exotic skills are learned for one weapon each, and specializations are offered from the game data.
- Knowledge from software, extra native languages, and bonuses that swap a skill's attribute.
- In play the app checks price, highest rating and karma left before it writes an improvement,
  MAG included. Changes made together are checked together.

### Fixed
- Raising SR4 skills in play: a new one costs 4 karma, and ratings above 6 cost double.
- SR5 Aptitude couldn't reach 7 at creation; SR4 Aptitude lifted every skill instead of one.
- Of qualities that are in two books under one name, the wrong one's data could be used.

### Known gaps
- SR4 skills, groups and their maximums match the saves, apart from the files named in the tests.
  SR5 files store no dice pools, and saves hold almost no prices paid in play, so those rest on
  worked examples.
- Raising one skill of an SR4 group breaks the group for good, and the app doesn't warn first.
- Skills above 6 that a dragon starts with can't be raised in play.

## [0.67.1] - 2026-12-25

### Fixed
- The commit for 0.67.0 held only its version number and this changelog. This one holds the code.

## [0.67.0] - 2026-12-25

### Added
- Traditions, mentor spirits with their choices, bound spirits and foci, while building and in play.
- Initiation with group, ordeal and schooling, and the metamagic, art or power it teaches.
- Spells, rituals, preparations and adept powers can be learned in play, with their karma.
- Mystic adepts: SR4 divides Magic between spells and powers, SR5 buys power points.
- The sheet shows spell and power dice and drain; in play they are rolled for the chosen Force.
- Magic is read from both editions' files and written to Chummer5a files.

### Fixed
- Mentor Spirit couldn't be taken by a magician or adept built with priorities.
- Qualities given by a tradition or mentor come and go with it.
- The export refuses names from a character file that could change the structure of the XML.

### Known gaps
- 63 saved bonuses and 10 drain values were compared over 432 files; the files that differ are named
  in the tests. Saves hold no spell pools or power point totals, so those rest on worked examples.
- The cost of SR5 initiation is rounded up, as one saved character shows; the rule only says
  "rounded".
- Custom traditions can't choose their spirits, a grade's free lesson can't be a spell, and SR5
  mystic adepts can't buy power points with karma in play.

## [0.66.0] - 2026-12-25

Run `make migrate` once to rebuild the game data; without it SR4 weapons have no ranges.

### Added
- Weapons show their final numbers on the sheet, in play and in print: pool, damage, AP, accuracy,
  reach, modes, recoil, ammunition, ranges and concealability, with accessories, modifications,
  ammunition, implants, qualities and powers counted. In play a click on the pool rolls it.
- Ammunition is loaded into a weapon and changes its damage and AP.
- Unarmed attacks, underbarrel weapons, and the natural weapons of metavariants and qualities.
- Accessories go on a mount of their own, which can be chosen; SR4 modifications take slots. The
  shop says when there is no room.
- Weapons and their parts can be switched off, and made wireless in SR5.
- SR5 armor shows what it adds against fire, cold, electricity and the like.

### Fixed
- Rolling a pool of 0 dice rolled one die.

### Known gaps
- 249 weapon bonuses and the encumbrance of every SR4 sample were compared with the saves. 18
  bonuses differ, each for a known reason. Chummer's files store no final weapon totals, so those
  are checked only with worked examples.
- Pairs of matching weapons, SR4 elemental armor and the special modification limit are missing,
  and 13 SR4 weapons have no range table.
- Weapons of SR5 characters made before this version aren't wireless until switched on.
- Vehicle weapons still show their own numbers only.

## [0.65.0] - 2026-12-25

### Added
- Vehicles and drones show their numbers with mods: Handling, Speed, Acceleration, Body, Armor,
  Pilot, Sensor, Seats, damage boxes and slots, on the sheet and in the play view.
- Pools for driving, gunnery, jumping in and drones acting alone, with Handling and Sensor limits
  in SR5, control rigs and autosofts. In the play view a click rolls them.
- SR5 weapon mounts are built from the parts the rules allow, with their price and availability.
  Mounts hold one weapon each, and vehicles are sold with their weapons in place.
- The shop lists only what suits a vehicle, mount, sensor or drone arm, and says when mods take
  more slots than there are. Parts can be fitted, taken off and sold in play.

### Fixed
- Imported vehicle mods and mounts that aren't installed no longer count.

### Known gaps
- Chummer's files don't store numbers after mods, or vehicle pools, so these are checked only with
  worked examples. All 57 vehicles in the samples can be worked out.
- Changing a mod's rating in play means selling and buying it again. Drone initiative, Matrix
  damage, Smartsoft and SR4's sensor upgrade mod and commlink upgrade limits are missing.
- Vehicle weapons show their own damage and AP, without ammunition or accessories.

## [0.64.0] - 2026-12-25

### Added
- Capacity is counted for cyberware, gear and SR5 armor. The shop warns when a part doesn't fit,
  and a new character can't be saved with more than fits. (SR4 limits armor only under an optional
  rule, so it isn't limited here.)

### Fixed
- Parts that came with an item in an SR5 file are marked as such when imported.

### Checked
- Everything fitted in Chummer's 34 SR5 samples fits by this count, and in its 398 SR4 samples
  too, but for 14 items of published NPCs whose own numbers don't add up.

## [0.63.2] - 2026-12-25

### Fixed
- A quality can't be gained in play without the karma for it.
- An implant or quality is no longer refused in play because the character can't have a quality it
  brings. It is bought without that quality, and the sheet says so.

### Checked
- The qualities metatypes give match those marked as racial in Chummer's samples: 49 in SR4 files
  and all in SR5 files. Most SR4 samples were saved before Chummer recorded them.

## [0.63.1] - 2026-12-25

### Fixed
- Long names in a list pushed the Add button past the edge of the page.

## [0.63.0] - 2026-12-25

### Added
- Qualities that come with a metatype, an implant or another quality are given free, and leave
  with what brought them, both while building and in play.
- Qualities can be gained and bought off in play, at double cost, from the "Change Qualities"
  section. The cost of buying one off can be changed.
- Qualities that can be taken more than once, such as Will to Live, can be.
- What a quality, power or item applies to is picked from a list of what it allows, instead of
  typed. Free text is still possible where the rules leave it open.

### Changed
- SR4 sheets show Initiative with passes, not with SR5's extra dice.

### Known gaps
- Traditions and mentor spirits don't bring their qualities yet; they arrive with the magic update.
- Characters made before this version don't get their metatype's qualities by themselves. They can
  be added under "Change Qualities", with the karma this costs given back under "Career".

## [0.62.0] - 2026-12-25

### Added
- Dice pools for every skill, with all bonuses: from gear, implants, qualities, powers, skill
  software and hardwiring. Untrained skills are listed where they can be tried.
- SR5 limits, and the tests made with attributes alone: composure, memory, defense, resisting
  damage, toxins, diseases, addiction and spells, and recovery.
- Bonuses that count only sometimes, such as +2 when climbing, are listed beside what they affect.

### Changed
- The play view rolls initiative by the edition's rules (SR5 adds its dice up; it counted hits),
  and works out wound penalties for each monitor separately, with pain tolerance.

### Fixed
- Imported SR4 characters were missing every bonus from their qualities, and the skill chosen for
  implants such as a reflex recorder. Import them again to get these.
- Imported SR4 vampires and other infected paid for attribute points their infection gives.
- A drug that is only carried no longer has an effect.

### Known gaps
- SR4 pools were compared with the 31,404 saved in Chummer's sample characters: all but 17 match,
  and those have known causes, mostly mentor spirits and mystic adepts' split Magic. SR5 samples
  save no pools, so SR5 is checked only against worked examples.

## [0.61.0] - 2026-12-25

### Added
- SR5 Life Modules: all 165 modules with their versions. Pick one for each stage of life; choices
  such as languages, cities and skills are asked for, and what a module gives is free. Levels
  bought on top are kept when modules change.
- Knowledge skills can be raised and lowered after adding them.

### Known gaps
- Exporting such a character to Chummer leaves out the modules themselves, so Chummer counts its
  karma differently.

## [0.60.1] - 2026-12-25

### Fixed
- Taking out cyberware or bioware gave its Essence back, and the Magic or Resonance it had burned.
  The loss now stays, and later augmentations use it up first.

## [0.60.0] - 2026-12-25

### Added
- Characters in play can buy, fit, wear and sell anything from the catalogue. Each change is kept in
  the career history with what was really paid.
- New characters start play with the karma and nuyen their edition lets them keep, plus the roll for
  their lifestyle. Imported characters already in play bring their karma and nuyen.
- History entries that don't fit the character are listed instead of being ignored.

### Fixed
- Raising an attribute with karma started from the augmented value, which made augmentations count
  as natural levels.
- Restoring a JSON backup applied the career history twice, doubling contacts and qualities gained
  in play. Older backups restore correctly too.
- A new or imported character is saved completely or not at all.
- Raising Magic or Resonance, or a skill known only through a group, cost karma and did nothing.

## [0.59.1] - 2026-12-25

### Fixed
- The shop quotes what an item will really add to the total: parts of parts were shown as free, and
  a troll's lifestyle at half price.
- SR4 parts of augmentations can have their own grade.
- Born Rich and In Debt change how much can be turned into nuyen, and an SR5 trust fund pays for a
  lifestyle.
- Vehicles come with their weapon mounts and weapons, and gear with the weapons it adds.

### Added
- The builder lists bonuses that aren't applied yet.

## [0.59.0] - 2026-12-25

### Added
- Items can hold other items: accessories on weapons, mods in armor and vehicles, ware in cyberlimbs,
  plug-ins in gear. Anything sold with parts comes with them. Capacity, mounts and vehicle weapon
  mounts aren't checked or offered yet.
- The builder sells gear and lifestyles as well as weapons, armor, vehicles and augmentations.
- Character sheets apply bonuses from qualities, adept powers, metatypes, augmentations, gear and
  worn armor, and list the ones they can't apply yet.
- Prices follow the full rules of each edition: grades, discounts, packs of ammunition, parts priced
  by what they go in, and lifestyles.
- SR4 sheets show impact armor, and heavy armor slows a character down.
- Importing `.chum` and `.chum5` files keeps what is fitted in items, lifestyles, and bonuses the
  player added by hand.

### Changed
- A quality or power that needs a choice, such as Exceptional Attribute, asks for it.

## [0.58.1] - 2026-12-25

### Fixed
- A changeling's mutations must balance and stay within 30 karma; before, any number was free.
- SR5 characters can't be created with no Essence left.
- Importing `.chum5` files: ammunition is priced per 10 rounds, contacts made free by a quality
  cost nothing, free attribute levels are kept, and Prototype Transhuman covers the bioware the
  player chose.

## [0.58.0] - 2026-12-25

### Added
- SR5 Karma builds ("Point Buy" and its variants), with no priorities.
- SR5 characters account for all their karma. Attributes, skills, groups, knowledge skills and
  specializations can be raised with karma on top of points, and a skill above its group.
- Skills that come free with an SR5 magic priority.
- Up to 10 karma (or the preset's limit) turns into nuyen when the gear costs more than the priority
  gives. Spells, complex forms, contacts and mystic adepts' power points beyond the free ones cost
  karma.
- SR5 rules on one attribute at its maximum, one specialization per skill, and power points.

### Fixed
- Importing `.chum5` files: skills had no names, skill groups were lost, every quality counted as
  negative, bioware became cyberware, spells had no drain, and prices or Essence given as formulas
  became 0. What can't be imported is listed in the character's notes.
- Exporting to `.chum5` keeps skill groups, specializations and what was bought with karma.
- SR5 Essence: Biocompatibility, 'Ware Intolerance, Sensitive System, Prototype Transhuman and
  Adapsin count, and genetic work has no grade.

## [0.57.1] - 2026-12-25

### Fixed
- Augmentations are paid for, and gear priced by rating or grade no longer costs 0¥. Ratings can be
  chosen for gear, and the price where the rules leave it open.
- Losing Essence lowers Magic and Resonance.
- SR4: the smaller of the cyberware and bioware Essence totals counts half, and second-hand ware
  costs 1.2 times the Essence.
- Vehicles can be added to a new character without breaking its checks, and the same item can be
  bought more than once.

## [0.57.0] - 2026-12-25

### Added
- SR4 characters can be built with 750 karma as well as 400 build points.
- SR4 creation costs and limits are complete for attributes, skills, groups, specializations,
  knowledge skills, qualities, contacts, enemies, spells, complex forms and nuyen.
- Import SR4 Chummer files (`.chum`). Whatever can't be brought over is listed in the notes.
- Skill groups, native languages, knowledge specializations, enemies, and ratings for adept powers
  and SR4 complex forms.
- Taking Magician, Adept, Mystic Adept or Technomancer in SR4 gives Magic or Resonance.

### Fixed
- Dice pools on the sheet left out the attribute.
- SR4 Magic and Resonance were charged for their first, free point, and reaching an attribute's
  maximum didn't cost its extra 15 BP.
- Broken text in a character file is reported instead of being replaced.

## [0.56.0] - 2026-12-25

### Added
- SR5 build methods: Sum-to-Ten, and priority presets with their own level arrays, money tables,
  quality limits and contact points (Street Level, Prime Runner, High Life, …). House rules in a
  preset that aren't applied yet are named when choosing it.
- Characters keep the build method they were made with, including through Chummer import and export.
- The bar at the bottom of the builder shows every budget, worked out by the rules engine.
- An end-to-end test runs the real interface in headless Chrome against the real commands.

### Fixed
- Adept powers, complex forms and vehicles are listed for the character's own edition. SR4 showed
  SR5 powers and complex forms, and both editions' vehicles.
- Exporting a character without priorities no longer writes made-up ones.

## [0.55.1] - 2026-12-25

### Fixed
- SR5 special attribute points depend on the metatype (priority A: human 9, elf 8, troll 5), instead
  of 13, 11, 9, 4 or 1 for everyone. Priorities a metatype can't use are refused, and the extra
  karma some metavariants cost is mentioned.
- SR5 starting Magic or Resonance depends on the tradition (priority B: adept 6, others 4).
  Traditions that aren't available at a priority are refused.
- An error while checking a draft is shown instead of leaving the previous result on screen.

## [0.55.0] - 2026-12-25

### Added
- The quality list shows which qualities a character can't take, and why: metatype, other qualities,
  Magic or Resonance, skills, Essence and copy limits. Qualities already on the draft that no longer
  fit are marked.
- Requirement checker in the core crate for every kind of item. Conditions about things the app
  doesn't track yet never block an item. Only qualities use it so far.

## [0.54.1] - 2026-12-25

### Fixed
- Raising a skill or attribute charged its karma twice. Existing characters are corrected too: the
  duplicate entries stay in the ledger but no longer count.
- An unreadable ledger event, priority selection or tradition now stops the character from loading
  with an error. 0.54.0 only did this for the ledger list, not for the sheet and its totals.
- Errors loading the ledger, character list or recent campaigns are shown.

## [0.54.0] - 2026-12-25

### Added
- New characters can be any metatype or metavariant in the game data, with its own attribute limits.
  Qualities a metatype comes with are listed but still have to be added by hand.
- Chummer 5 import keeps the metavariant and attribute limits, and accepts shapeshifters and other
  metatypes that used to be refused.

### Fixed
- SR4 characters now pay BP for their metatype.
- SR4 dwarves start at Strength 3 (was 2); SR4 orks have Body 4-9 (was 3-8).
- Chummer 5 export writes racial minimums and maximums, so attributes are read back correctly.
- A ledger event that can't be read is reported instead of being left out of the character's totals.
- A failed Chummer import no longer leaves an empty character behind.
- A crafted character file could use up all memory through a huge pick count.

## [0.53.0] - 2026-12-25

### Added
- Effects engine in the core crate: turns the `<bonus>` data of qualities, ware, powers and gear into
  effects, with the SR4 and SR5 stacking rules, attribute limits and cyberlimb averaging. Tags it
  doesn't understand are reported. Not yet used by the UI.
- Check against Chummer 5: attribute totals for all 34 of its sample characters.
- `docs/parity/`: specifications of every bonus tag, and a generated coverage report.

### Fixed
- Chummer 5 files from older versions imported every attribute one or more points too high.

## [0.52.0] - 2026-12-25

### Added
- Formula evaluator in the core crate for rating-based prices, availability, essence and capacity
  (`Rating * 500`, `(Rating * 6)R`, `FixedValues(..)`, `Variable(..)`, `8/[6]`). Checked against every
  such formula in the SR4 and SR5 data. Not yet used by the UI.

## [0.51.0] - 2026-12-25

### Added
- Generic game-data catalogue: every named item in the SR4 and SR5 Chummer data files, with all of
  its fields (6,927 SR4 and 9,423 SR5 items). Not yet used by the UI.
- `Edition::SR6` in the model and schema, with the 112 sixth-edition entries the 6e fork provides.
  SR6 characters can't be created yet and say so.
- `personafix-migrate --sr6-path`.
- Chummer parity plan in `docs/harness/backlog.md`.

### Fixed
- Installed apps can create campaigns: schema migrations are now embedded instead of being read
  from the developer's source folder.
- Campaigns from older versions are upgraded when opened.
- An unreadable edition or metatype in the character list is now an error, not "SR5" or "Human".

## [0.50.1] - 2026-12-25

### Fixed
- Chummer 5 import no longer fails with ``duplicate field `priorityskills` ``; Chummer5a writes that
  element twice. All 34 of Chummer5a's own test characters now parse.
- Chummer 5 import now includes the metatype minimum in attribute values (previously imported too low).
- Chummer 5 import now reads priorities saved as `"B,3"` (previously dropped).
- Mundane characters no longer import with a Magic or Resonance rating.
- Importing an unsupported metatype is now an error instead of silently producing a Human.
- Installer version in `tauri.conf.json` now matches the project version (was 0.5.0).
- Clippy and rustfmt failures on the current toolchain.

### Changed
- `make migrate` and the data tests read SR4 data from `vendor/ChummerGenSR4`.

### Restored
- `LICENSE-MIT`, `LICENSE-APACHE`, `icons/icon.png` and the implementation plan document.

## [0.50.0] - 2026-06-21

### Changed
- Edition (SR4/SR5) is now a campaign-level setting, not a per-character setting.
  - `campaigns` table gains an `edition` column (migration 00006).
  - `create_campaign` IPC now requires an `edition` argument; it is stored on the campaign row.
  - `Campaign` struct and TypeScript interface both expose `edition`.
  - The edition selector moved from the "New Character" form to the "New Campaign" form on the home screen (toggle buttons instead of a dropdown).
  - When a campaign is created or opened the edition state syncs automatically, triggering game-data reload for the correct ruleset.
  - The campaign character-list screen shows the edition as a badge; character creation inherits it without offering an override.

## [0.49.0] - 2026-06-21

### Added
- Open Campaign dialog now starts in the campaigns storage directory (`~/.local/share/personafix/campaigns/` on Linux) instead of the home root, eliminating the multi-minute freeze on first open.
- New `get_campaigns_dir` IPC command; campaigns directory path is shown on the home screen so users know where files are stored.
- Recent campaigns list now shows the full file path beneath the name so duplicate-named campaigns are distinguishable.
- Per-entry error display: if a recent campaign fails to open, the error appears inline next to that entry (rather than replacing the page-level error).
- Campaign name deduplication: creating a campaign with an existing name auto-appends ` (2)`, ` (3)`, etc. instead of silently overwriting.
- "← Home" button in the campaign character-list screen to return to campaign selection.
- "← Back" button in BuilderShell header to discard the draft and return to the campaign screen.
- `cancelDraft` store action: clears `draft` and `validationErrors`.

## [0.48.3] - 2026-06-21

### Fixed
- SR5 Technomancer: `setPriority` / `setMagicTradition` now correctly routes the
  starting value to `attributes.resonance` (not `magic`) when tradition is Technomancer;
  added `setResonance` store action; AttributePanel magic/resonance slider now shows
  "RES" label and calls `setResonance` for Technomancers.
- SR5 Technomancer: SummaryBar SAP calculation now reads `attributes.resonance` instead
  of `attributes.magic` when computing points spent above starting value.
- SR5 quality karma limit: SummaryBar now checks positive and negative pools separately
  (both must stay ≤ 25k) instead of `|net| > 25` which missed balanced-but-over-limit builds.
- SR5 priority table: `SR5_MAGIC_STARTING["B"]` corrected from 6 to 4 (SR5 CRB p. 65).

## [0.48.1] - 2026-06-21

### Fixed
- Tauri error objects now display the human-readable `.message` field instead of `[object Object]`
  - Added `fmtErr()` helper in `src/utils.ts`; replaced all `String(err)` catch clauses in `App.tsx` and `SavedCharacterView.tsx`
  - Fixed dead-code warning: `open_campaign` Tauri wrapper now delegates to `open_campaign_db` helper

## [0.48.0] - 2026-06-21

### Added
- P16: Play Mode — full-screen `PlayView` with condition monitors, wound modifier, initiative roller, edge tracker, and dice roller
  - `DiceRoller.tsx`: reusable `rollPool()`, `DieIcon`, `DiceRollerPanel`
  - "⚔ Play" button in character sheet header; "← Sheet" returns
- P15: Print sheet now includes Gear and Notes sections
- P14: Chummer 5 import/export
  - New `crates/import-export` crate: parses `.chum5` XML via `quick-xml`/serde, maps to `CharacterBase`
  - `import_chummer_character` / `export_chummer_character` IPC commands
  - "Import Chummer…" button in campaign character list; "↓ Chummer" export in character sheet header
- P13: Campaign persistence layer
  - "Open…" file-picker button to open existing `.srx` campaign files
  - Recent campaigns list (LRU JSON at `{data_dir}/personafix/recent_campaigns.json`)
  - JSON character backup/restore: `export_character_json` / `import_character_json` IPC + UI buttons

## [0.45.0] - 2026-06-20

### Added
- P12-4: Specializations on existing skills — add/display per skill.
  - `addSpecialization` / `removeSpecialization` store actions
  - L2 roundtrip test: specializations survive save/load (skills_json roundtrip)
  - SkillPanel: inline add-specialization input + Enter/button per skill row (capped at 1 per skill); chips with remove button
  - SavedCharacterView: "Active Skills" SheetSection shows skills with specialization chips (↳ name +2)
  - Print sheet shows specializations as indented sub-rows under each skill

## [0.44.0] - 2026-06-20

### Added
- P12-3: Effective armor display with edition-specific stacking rules.
  - `effective_armor(ratings)` method on `CharacterRules` trait; SR4 = full sum, SR5 = highest + floor(each-additional / 2)
  - `effective_armor: u32` field on `ComputedCharacter`, computed in both SR4 and SR5 `apply_improvements`
  - L1 tests for both stacking rules (sr4 full-sum, sr5 stacking)
  - SavedCharacterView Derived Stats shows effective armor when armor is equipped; "(stacked)" label for SR5 multi-armor
  - Print sheet shows Effective Armor in derived stats block

## [0.43.0] - 2026-06-20

### Added
- P12-2: Initiation & Submersion for career Awakened/Emerged characters.
  - `initiation_karma_cost(grade)` and `submersion_karma_cost(grade)` default methods on `CharacterRules` trait (formula: 10 + grade × 3)
  - `initiation_grade: u8` and `submersion_grade: u8` on `ComputedCharacter`
  - Projection tracks grades from `Initiated`/`Submerged` ledger events
  - `initiate` and `submerge` store actions
  - `Initiated` and `Submerged` variants added to TypeScript `LedgerEvent` type
  - SavedCharacterView: Initiate/Submerge buttons in Karma Improvements panel (shows for Awakened traditions and Technomancers)
  - Grade displayed in Derived Stats block when > 0
  - `formatEvent` handles Initiated/Submerged in ledger timeline

## [0.42.0] - 2026-06-20

### Added
- P12-1: Magician tradition sub-selection for SR5 Magicians and Mystic Adepts.
  - `tradition_name: Option<String>` field on `CharacterDraft` and `CharacterBase`
  - DB migration `00005_tradition_name.sql` (nullable TEXT column)
  - `update_tradition_name` Tauri IPC command + `update_tradition_name_db` testable core
  - L2 roundtrip test `test_tradition_name_roundtrip` verifies save/load/update/clear
  - MagicPanel shows Hermetic / Shaman / Other toggle buttons for SR5 Magician/MysticAdept
  - SavedCharacterView header and print sheet display tradition alongside archetype
  - `setTraditionName` action in `characterStore`

## [0.41.0] - 2026-06-20

### Added
- P11-4: Bioware essence halving audit confirmed — no code fix needed.
- `docs/dev-journal/2026-06-20-bioware-essence-halving.md` explains that Chummer's bioware
  XML pre-halves essence costs at the source (Cat's Eyes `<ess>0.1</ess>` is already
  the effective 0.1E), so the grade-multiplier-only engine is correct for both
  cyberware and bioware.
- `docs/sr5-parity-checklist.md` updated: bioware essence halving marked verified.
- Bump 0.40.0 → 0.41.0; P11-4 done. All P11 items complete.

## [0.40.0] - 2026-06-20

### Added
- P11-3: Contact karma improvement in career view.
- `handleContactImprove` in SavedCharacterView: applies `ContactChanged` + `KarmaSpent` events.
- Contacts section in Karma Improvements panel: +C and +L buttons per contact (cost = new rating).
- Buttons disabled when not enough karma or at cap (6).
- `ContactChanged`, `ContactAdded`, `ContactLost` variants added to `LedgerEvent` TypeScript type.
- `formatEvent` updated to display contact change/add/lost events in career timeline.
- Bump 0.39.0 → 0.40.0; P11-3 done.

## [0.39.0] - 2026-06-20

### Added
- P11-2: Character notes — free-text backstory/run-log field per character.
- DB migration `00004_notes.sql` adds `notes TEXT NOT NULL DEFAULT ''` to `character_base`.
- `notes: String` field on `CharacterBase` (with `#[serde(default)]`).
- `update_notes` IPC command + `update_notes_db` function for efficient note-only saves.
- TypeScript: `notes` on `ComputedCharacter.base`, `updateNotes` store action.
- SavedCharacterView: "// Character Notes" collapsible section with textarea + Save button.
- Bump 0.38.0 → 0.39.0; P11-2 done.

## [0.38.0] - 2026-06-20

### Added
- P11-1: Knowledge/language skills — free-form player-defined skills added to model.
- `KnowledgeSkill` struct in `crates/core/src/model/skills.rs` (name, category, rating).
- `knowledge_skills: Vec<KnowledgeSkill>` on `CharacterDraft` and `CharacterBase`.
- DB migration `00003_knowledge_skills.sql` adding `knowledge_skills_json` column.
- IPC: `save_character_base_db`/`get_character_db` updated to persist/load knowledge skills.
- TypeScript: `KnowledgeSkill` interface, `KNOWLEDGE_SKILL_CATEGORIES` constant, store actions.
- SkillPanel: Knowledge & Language Skills sub-section with name input, category select, rating stepper.
- SavedCharacterView: knowledge skills section in character sheet and print layout.
- Bump 0.37.0 → 0.38.0; P11-1 done.

## [0.37.0] - 2026-06-19

### Added
- P10-4: Print/export character sheet.
- "⎙ Print" button in saved character sheet header triggers `window.print()`.
- Hidden `#print-sheet` div rendered alongside the main view; hidden on screen,
  revealed by `@media print` CSS rule which hides all other body content.
- Print layout includes: attributes grid, derived stats, qualities, augmentations,
  skills, spells/powers/forms (by tradition), contacts, weapons, armor, vehicles.
- `@media print` rules in `index.css` with `attr-box`, `item-row`, `grid-2` classes.
- Bump 0.36.0 → 0.37.0; P10-4 done.

## [0.36.0] - 2026-06-19

### Added
- P10-3: Vehicles migration and builder panel.
- SR4 (483 vehicles) and SR5 (380 vehicles) parsed from `vehicles.xml` via
  `ChummerVehicles`/`XmlVehicle`/`ParsedVehicle` types; seeded into `vehicles` table.
- `get_vehicles` IPC command; `query_vehicles_db` in commands.rs.
- `GameVehicle` in gameDataStore; loaded in parallel on startup alongside other data.
- `DraftVehicle` in characterStore; `addVehicle`/`removeVehicle` actions; 
  `CharacterDraft.vehicles` typed as `DraftVehicle[]` (was `unknown[]`).
- GearPanel extended with "Vehicles" section tab (alongside Weapons/Armor).
- SavedCharacterView: Vehicles section in character sheet; `base.vehicles` typed.
- L3a smoke test extended: asserts vehicles non-empty from real game_data.db.
- SR5 parity checklist updated: vehicles checked.
- Bump 0.35.0 → 0.36.0

## [0.35.0] - 2026-06-19

### Added
- P10-2: `docs/sr5-parity-checklist.md` — SR5-specific parity checklist covering
  priority table, awakened subtypes, contacts, skills, qualities, augmentations,
  weapons/armor, complex forms, career play, and character sheet. Items checked/unchecked
  based on current implementation state.
- Bump 0.34.0 → 0.35.0

## [0.34.0] - 2026-06-19

### Added
- P10-1: Dice roller integrated into saved character sheet (collapsible section).
- SR4/SR5 dice pool mechanic: roll N d6, each 5/6 is a hit; die faces shown color-coded
  (green = hit, red = 1, gray = miss); hit count prominent; glitch and critical glitch
  detection (>half dice are 1s = glitch; glitch + 0 hits = critical glitch).
- Quick Roll shortcuts: each skill pool (rating + linked attribute) shown as a button;
  clicking pre-fills pool size and immediately rolls.
- Edge Roll button: adds the character's edge attribute to the current pool.
- Roll history: last 10 rolls shown most-recent-first.
- Backlog extended with P10-1 (done), P10-2 SR5 parity checklist, P10-3 vehicles, P10-4 print.
- Bump 0.33.0 → 0.34.0

## [0.33.0] - 2026-06-19

### Fixed
- P9-1: `DraftAdeptPower.cost` was typed as `string` in TypeScript but `i32` in Rust;
  serde would reject the IPC payload on any save with adept powers. Fixed by storing cost
  as integer centessences (`number`, e.g. 25 for 0.25 PP) matching the Rust type. Display
  converts with `ppFromCentessence()`. `handleAddPower` converts from GameAdeptPower's
  decimal string via `Math.round(parseFloat(gp.cost) * 100)`.

### Added
- P9-1: `ComputedCharacter.base` now exposes all `CharacterBase` fields: `qualities`,
  `augmentations`, `spells`, `adept_powers`, `complex_forms`, `contacts`, `weapons`,
  `armor`, `magic_tradition`. Previously only `skills` was typed, causing the sheet view
  to show a blank equipment section.
- P9-1: `SavedCharacterView` now shows collapsible "// Character Sheet" section with
  Qualities (positive/negative), Augmentations (type badge, grade, essence), Spells
  (category, type, drain), Adept Powers (PP cost), Complex Forms (target, duration,
  fading), Contacts (connection/loyalty + archetype), Weapons (category, damage), and
  Armor (armor value). Section only rendered for the character's tradition.
- P9-1: Nuyen Spend button in the Career section (alongside Karma and Nuyen Received).
  Guards against spending more than available balance.
- SR4 parity checklist updated to reflect phases 1–5 completion.

## [0.32.0] - 2026-06-19

### Added
- P8-1: SR5 complex forms panel for Technomancers.
- Migration: parses `complexforms.xml` (38 SR5 forms); `ParsedComplexForm`,
  `ChummerComplexForms`, `XmlComplexForm` types added; `parse_complex_forms()` in sr5.rs.
- DB seeder seeds `complex_forms` table with id/name/target/duration/fading/edition.
- `GameComplexForm`, `query_complex_forms_db`, `get_complex_forms` IPC command.
- `gameDataStore`: `complexForms` state, loaded alongside spells/powers on startup.
- `characterStore`: `DraftComplexForm` type; `addComplexForm`/`removeComplexForm` actions.
- `MagicPanel`: Technomancers see a real complex form browser with search + dropdown +
  Resonance-rating cap tracker; fading value shown per form.
- L3a smoke test extended: asserts complex_forms non-empty and all fading values present.
- Bump 0.31.0 → 0.32.0; P8-1 done.

## [0.31.0] - 2026-06-19

### Added
- P7-1: Accessibility settings panel — color theme switcher and font selector.
- Five color themes: Cyber Dark (default), High Contrast Dark, Colorblind R/G safe
  (Deuteranopia/Protanopia), Colorblind B/Y safe (Tritanopia), Light mode.
- Themes implemented via CSS custom properties (RGB channel format) on `[data-theme]`
  so Tailwind `/NN` opacity modifiers work correctly at runtime.
- OpenDyslexic font bundled from system installation (SIL OFL) in `public/fonts/`;
  `@font-face` declarations in `index.css`.
- Font selector: Fira Code mono (default), System sans-serif, OpenDyslexic.
- Font size stepper: Small (13px), Normal (15px), Large (17px), X-Large (20px).
- `settingsStore.ts` (Zustand persist → localStorage key `personafix-settings`).
- `SettingsPanel.tsx` modal with theme buttons, font radio, size stepper.
- Settings gear button in home screen (top-right) and builder header.
- `index.css`: all hardcoded hex colors migrated to CSS variables; scrollbar,
  select arrow, focus ring, and inputs all theme-aware.
- Fixed pre-existing clippy `type_complexity` lint in `commands.rs` (SpellRow type alias).
- Bump 0.30.0 → 0.31.0; P7-1 done.

## [0.30.0] - 2026-06-19

### Added
- P6-5: SR5 adept powers panel. Parses `powers.xml` from chummer5a (109 SR5 powers);
  seeds `adept_powers` table in `game_data.db`; `get_adept_powers` IPC command.
- `DraftAdeptPower` type in characterStore; `addAdeptPower`/`removeAdeptPower` actions.
- `GameAdeptPower` type in gameDataStore; loaded alongside spells on startup.
- MagicPanel: Adept/MysticAdept characters see a real power browser with search +
  dropdown + pool tracker (PP spent/total = Magic rating); zero-cost and leveled powers
  supported.
- L3a smoke test extended: asserts adept powers non-empty and all costs parse as
  non-negative decimals.
- Bump 0.29.0 → 0.30.0; P6-5 done.

## [0.29.0] - 2026-06-19

### Added
- P6-4: SR5 contact free pool (Charisma × 3). SR5 validation warns when total
  contact points (sum of connection + loyalty) exceed free pool; overflow flagged
  as a Warning (not Error) with message showing karma cost
  (L1 tests: validate_contacts_over_free_pool_flagged_as_warning,
   validate_contacts_within_free_pool_is_clean)
- ContactPanel: SR5 mode shows "X/Y free (CHA × 3)" + "+N karma overflow" in yellow
  when over pool; SR4 mode unchanged (BP per point)
- Bump 0.28.0 → 0.29.0; P6-4 done

## [0.28.0] - 2026-06-19

### Added
- P6-3: SR5 special attribute pool. `special_attribute_points(metatype_priority) -> i32`
  in sr5_priority.rs (A=13, B=11, C=9, D=4, E=1)
- SR5 validation checks that magic above starting + edge above racial min ≤ special pool;
  error on "special_attribute_pool" field (L1 tests: overspent_errors + within_budget_passes)
- SR5 magic slider in AttributePanel now allows values up to racial max (6) above the
  starting value; shows SAP used in yellow/red next to the slider
- AttributePanel shows special pool summary "(used/total) includes Edge above racial min"
- SummaryBar shows "SAP: X/Y" chip for SR5 drafts, turns red when over budget
- `SR5_SPECIAL_ATTR_POINTS` constant exported from characterStore
- Updated `validate_magic_over_priority_max_errors` test to `validate_magic_over_racial_max_errors`:
  now tests magic > 6 (true racial cap) rather than magic > starting value
- Bump 0.27.0 → 0.28.0; P6-3 done

## [0.27.0] - 2026-06-19

### Added
- P6-2: SR5 Awakened subtype enforcement. `MagicTradition` enum (Magician, Adept,
  MysticAdept, Technomancer) added to Rust model (`crates/core`) and stored in
  `character_base.magic_tradition` SQLite column (migration 00002)
- `MagicTradition` field on `CharacterDraft` and `CharacterBase` (serde-defaulted
  for backwards compatibility)
- SR5 validation: non-Mundane magic priority requires `magic_tradition` to be set
  (L1 test: `validate_magic_tradition_required_when_awakened`)
- PriorityPanel: tradition selector appears when magic priority ≠ E; shows
  Magician / Adept / Mystic Adept / Technomancer buttons with descriptions
- MagicPanel: gates spell list to Magician/MysticAdept; shows Adept Powers
  placeholder (with power point budget) for Adept/MysticAdept; shows Complex Forms
  placeholder for Technomancer; Mundane SR5 characters see a "no magic" message
- `setMagicTradition` action in character store
- `setPriority` auto-clears tradition to null when magic priority switches to E;
  auto-sets "Magician" as default when first choosing a non-E magic priority
- DB save/load paths updated to persist `magic_tradition`
- Bump 0.26.0 → 0.27.0; P6-2 done

## [0.26.0] - 2026-06-19

### Changed
- Panel layout consistency (P6-1): Qualities, Augmentations, Gear, and Magic panels
  now share the Skills panel UX pattern — filters on top, search + drop-down select +
  Add button in the middle, installed/selected list at the bottom
- **QualityPanel**: type filter chips → search + select (shows +/- and cost) → Add → list
- **AugmentationPanel**: type filter chips → grade chips + rating input → search + select
  (shows essence cost at chosen grade) → Add → installed list; essence preview shown
  next to rating for the currently-selected aug
- **GearPanel**: section tabs (Weapons/Armor) → category filter chips (weapons) →
  search + select (shows damage/mode for weapons, armor value for armor) → Add → list
- **MagicPanel**: category filter chips → type filter (Physical/Mana) → search + select
  (shows category/type/drain) → Add → known spells list; spell count now shows X/Magic
  and turns red if over the Magic-rating cap
- Bump 0.25.0 → 0.26.0; P6-1 done

## [0.25.0] - 2026-06-19

### Fixed
- Gear now tracks nuyen in `nuyen_spent`: `addWeapon`/`addArmor` increment
  `nuyen_spent` by item cost; `removeWeapon`/`removeArmor` decrement it. This
  makes SR5 nuyen budget enforcement and SR4 resource-BP enforcement live in the UI.
- SummaryBar SR4 now includes resource BP (`nuyen_spent / 5000`) in the total BP
  counter, with a "Res: N" breakdown chip — previously gear cost was invisible to
  the budget display
- ContactPanel: "BP" labels now read "karma" when the draft is SR5
- MagicPanel: "max: Magic rating in SR4" → "max: Magic rating" (edition-agnostic)
- Bump 0.24.0 → 0.25.0

## [0.24.0] - 2026-06-19

### Added
- SR5 magic/resonance validation (TDD): `validate_creation` now errors when a non-Mundane
  magic priority is chosen but `magic`/`resonance` attribute is `None`, and when the magic
  rating exceeds the priority maximum; 3 new tests (2 error cases + mundane regression)
- `magic_starting_rating(level)` helper in `sr5_priority.rs` returns `Some(6/3/2)` for
  A/B/C/D and `None` for E (Mundane)
- SR5 budget display in **SummaryBar**: Attr X/Y, Skills X/Y, Qual ±Xk, Nuyen ¥X/Y —
  numbers turn red when over-budget; budget derived from priority selection live
- SR5 attribute point budget display in **AttributePanel**: "X of Y attr points used"
  (Edge excluded — comes from metatype special pool per SR5 rules)
- SR5 skill point budget in **SkillPanel**: "Skills: X/Y | Groups: 0/Y"
- **Magic slider in AttributePanel** for SR5: shown when magic_or_resonance priority ≠ E;
  capped at priority maximum (6/6/3/2); "Mundane" note shown when E
- `SR5_ATTR_POINTS`, `SR5_SKILL_POINTS`, `SR5_RESOURCE_NUYEN`, `SR5_MAGIC_STARTING`
  exported from `characterStore` (mirror Rust `sr5_priority.rs` constants exactly)
- `setMagic` store action for the optional magic attribute
- **Auto-sync magic on priority change**: `setPriority(magic_or_resonance, level)` now
  sets `draft.attributes.magic` to the starting rating for that level (null if Mundane)
- **Draft initialization**: SR5 character starts with `magic = SR5_MAGIC_STARTING["C"]`
  (default priority C = Magician 3) instead of null, so the default draft is valid
- Bump 0.23.0 → 0.24.0; SR5 end-to-end verification phase begun

## [0.23.0] - 2026-06-19

### Added
- Career Timeline panel (P5-3): collapsible ledger view in `SavedCharacterView`
  loads `get_ledger` on expand and live-reloads after each applied event
- `formatEvent` renders each `LedgerEvent` variant as a labeled row with color:
  green for income (karma/nuyen received), red for spending, blue for improvements
- Unknown event types fall back to raw JSON so no events are silently dropped
- Bump 0.22.0 → 0.23.0; P5-3 done

## [0.22.0] - 2026-06-19

### Added
- Career event UI (P5-1 + P5-2): `SavedCharacterView` gains "Apply Event" controls
  for Karma Received and Nuyen Received; karma/nuyen totals update live after each event
- Karma Improvements panel (P5-2): collapsible section shows all 9 attributes with karma
  cost (+1 costs new_rating × 5) and all character skills with karma cost (new_rating × 2);
  buttons disabled when not enough karma available
- `applyEvent` action in `characterStore` calls `apply_event` IPC and updates
  `savedCharacter` with the returned `ComputedCharacter`
- `LedgerEvent` TypeScript union: KarmaReceived, KarmaSpent, NuyenReceived, NuyenSpent,
  SkillImproved, AttributeImproved (externally-tagged serde format)
- `ComputedCharacter.base.skills` and `base.attributes` added to TS interface so the
  improvement panel can show current ratings
- Bump 0.21.0 → 0.22.0; P5-1, P5-2 done; P5-3 doing

## [0.21.0] - 2026-06-19

### Added
- Gear/Weapons/Armor panel (P3-3): GearPanel.tsx with Weapons (742 SR4) and
  Armor (192 SR4) sections; searchable, weapons filterable by category; equipped
  items shown at top with remove button
- `get_armor` IPC command + `GameArmor` struct; armor loaded alongside other
  game data in `loadGameData`
- `DraftWeapon`, `DraftArmor` typed in characterStore; `addWeapon`, `removeWeapon`,
  `addArmor`, `removeArmor` store actions; `weapons`/`armor` arrays typed (were
  `unknown[]`)

## [0.20.0] - 2026-06-19

### Added
- Augmentations panel (P3-2): browse 436 SR4 cyberware/bioware items by type and
  name; choose grade (Std/α/β/δ/Used) and rating before install; essence cost
  shown per item and as running total; removal supported
- Magic panel (P3-5): browse 253 SR4 spells by category and type (Physical/Mana);
  warns when Magic attribute is 0; only known-category spells shown so Rust
  deserialization succeeds on character save
- `get_spells` IPC command + `query_spells_db` helper; `GameSpell` struct; `spells`
  loaded in `loadGameData` alongside existing game data types
- `DraftAugmentation`, `DraftSpell`, `AugmentationGrade`, `AugmentationType`,
  `GRADE_MULTIPLIER` added to `characterStore`; `augmentations`/`spells` typed
  (were `unknown[]`)
- SummaryBar essence display now computes remaining essence from installed
  augmentations using the Rust-matching formula
  `adjusted = floor(essence_cost * grade_multiplier / 100)`; turns red at ≤ 0
- Deleted dead `crates/data/src/sqlite.rs` + `pub mod sqlite` (P2-1): 11 `todo!()`
  stubs removed; `GameDataRepository` trait kept for future web backend
- Bump 0.19.0 → 0.20.0; mark P2-1, P3-2, P3-5 done

## [0.19.0] - 2026-06-19

### Changed
- Skills and Qualities panels now use real game_data.db data automatically (P3-1):
  game data loads on app mount and whenever the edition selector changes — no
  manual "Load Game Data" click required
- `handleStartBuilder` always loads game data before opening the builder (was
  conditional on it already being loaded, which left the builder on seed data if
  "Load Game Data" had never been clicked)
- Game data status in the new-character form is now a read-only status line
  ("Game data loaded" / "using built-in data") rather than a manual action panel;
  the path override and retry controls are collapsed into a `<details>` element
  shown only when the DB isn't found
- **Gate note:** L4 required — run `make dev`, open builder, confirm skill and
  quality lists have 78 / 483 SR4 entries instead of the ~10 seed entries

## [0.18.0] - 2026-06-19

### Added
- Game data pipeline (P1-1 + P1-2): both Chummer vendor repos were present;
  `make migrate` now produces `game_data.db` from SR4 (78 skills, 483 qualities,
  743 weapons, 192 armor, 439 augmentations, 253 spells) and SR5 data
- `game_data.db` added to `.gitignore` (contains copyrighted Shadowrun content;
  not redistributed — decision documented in `docs/dev-journal/2026-06-19-game-data-licensing.md`)
- L3a data-smoke test (`data_smoke_real_game_data_db`) un-ignored; passes green
  against the generated DB

## [0.17.0] - 2026-06-19

### Added
- Contacts panel (P3-4): tabbed "Contacts" view in BuilderShell lets you add
  contacts with name, archetype (Fixer, Street Doc, Decker, …), connection (1–6),
  and loyalty (1–6); remove button on each row
- `Contact` interface added to `characterStore.ts`; `contacts: unknown[]` typed as
  `Contact[]`; `addContact` / `removeContact` store actions
- SummaryBar now includes contact BP in the total (1 per connection + loyalty point)
  and shows a `Contacts: N` breakdown chip when contacts are present
- **Gate note:** L4 required — run `make dev`, add contacts, confirm BP counter updates

## [0.16.0] - 2026-06-19

### Added
- Character list / load screen (P3-6): after creating a campaign, existing
  characters are listed with name, edition, and metatype; each has an **Open**
  button that loads the character sheet via `get_character` IPC
- `listCharacters` and `loadCharacter` actions added to `characterStore`
- List auto-refreshes whenever returning to the campaign screen (after save or
  from SavedCharacterView), so newly saved characters appear immediately
- **← Characters** button in `SavedCharacterView` replaces "New Character"
  label — behavior unchanged (`reset()`) but now clearly navigates back to the
  list where you can create a new one or reopen another
- **Gate note:** L4 still required — run `make dev`, save two characters, use
  Open to reopen one

## [0.15.1] - 2026-06-19

### Fixed
- Incompatible quality warning message was inconsistent: first quality used
  display name, second used raw ID (e.g. "Lucky is incompatible with bad_luck"
  instead of "Lucky is incompatible with Bad Luck"); now looks up the
  conflicting quality's display name from the draft, falling back to ID if not
  found

## [0.15.0] - 2026-06-19

### Fixed
- Conflict detection end-to-end: `incompatible_with` was silently dropped at
  every layer between the DB and the UI; the warning rendered as empty
  - `query_qualities_db` now selects `incompatible_with_json` and deserializes
    it into `GameQuality.incompatible_with: Vec<String>`
  - `GameQuality` in `gameDataStore.ts` gains `incompatible_with: string[]`
  - `QualityPanel` now passes `gq.incompatible_with` through when mapping game
    data (previously hardcoded `[]`)
  - Fallback quality list adds **Lucky** (Positive, 20 BP, incompatible with
    Bad Luck) and wires `Bad Luck ↔ Lucky` mutual incompatibility — so the
    warning is testable without game_data.db

## [0.14.0] - 2026-06-19

### Added
- Conflict detection surfaced in the builder UI (P4-4):
  - SummaryBar now renders `Warning` items in yellow (`#f9c74f`) below `Error`
    items in red — each showing `[warn] [field] message` — so incompatible
    qualities are visible without blocking character creation
  - Qualities tab badge shows `~` in yellow when any incompatibility warning
    is present, alongside the existing `!` in red for hard errors
  - Added `cyber-yellow` / `cyber-yellow-dim` to the Tailwind color palette
- **Gate note:** L4 (human spot-check via `make dev`) still required before
  this checklist item is fully closed

## [0.13.0] - 2026-06-19

### Added
- L3a data-smoke test scaffold (`data_smoke_real_game_data_db` in `commands.rs`):
  verifies that `query_skills_db` and `query_qualities_db` return non-empty,
  well-formed SR4 rows from a real `game_data.db`; ignored until backlog P1-1
  produces the file; accepts `GAME_DATA_DB` env var to override the default path

## [0.12.0] - 2026-06-19

### Added
- SR4 conflict detection (P4-3): `SR4Rules::validate_creation` now reports an
  `Error` when both `magic` and `resonance` attributes are set simultaneously —
  a character cannot be both Awakened and a technomancer in SR4

## [0.11.0] - 2026-06-19

### Added
- SR4 conflict detection (P4-2): `SR4Rules::validate_creation` now reports an
  `Error` when augmentations collectively exceed 6.00 essence (remaining <= 0),
  reusing `calculate_essence` to guarantee consistency with `apply_improvements`

## [0.10.0] - 2026-06-19

### Added
- SR4 conflict detection (P4-1): `SR4Rules::validate_creation` now reports mutually
  incompatible qualities as `ValidationSeverity::Warning` using the existing
  `Quality::incompatible_with` field — conflicts are surfaced without blocking creation

## [0.9.0] - 2026-06-19

### Added
- Autonomous iteration harness scaffolding: SR4 parity checklist, ordered backlog,
  conflict-detection TDD seed (3 ignored tests), and deterministic driver workflow script
- Dev journal entry documenting the harness design and the dead-code correction for
  `SqliteGameDataRepository`

## [0.8.0] - 2026-04-12

### Added
- Character save flow: validate via rules engine, persist to campaign DB, display computed character sheet
- SR5 Priority selection panel with interactive table and smart swap
- SavedCharacterView showing attributes, derived stats, and career totals
- Developer Makefile with `make dev`, `make build`, `make test`, etc.
- GitHub Actions CI pipeline (test, clippy, fmt, TypeScript on push/PR)
- GitHub Actions release pipeline (build installers for Linux/macOS/Windows on version tags)
- Updated CLAUDE.md with Quick Start and CI/CD documentation

## [0.7.0] - 2026-04-12

### Added
- Character builder UI: BuilderShell with tabbed Attributes/Skills/Qualities panels
- Zustand characterStore managing draft state with IPC validation
- AttributePanel: +/- controls with racial min/max bounds, BP cost display
- SkillPanel: add from common list, adjust ratings 1-6
- QualityPanel: positive/negative with BP tracking, filter by type
- SummaryBar: persistent BP breakdown, essence, validation errors
- IPC commands: `get_racial_limits`, `validate_draft`, `save_character_base`
- 5 additional desktop IPC tests

## [0.6.0] - 2026-04-12

### Added
- Tauri 2.x desktop application shell at `apps/desktop/`
- IPC command surface: `create_campaign`, `open_campaign`, `list_characters`, `create_character`, `get_character`, `apply_event`, `get_ledger`
- React frontend skeleton with Vite + TypeScript + Tailwind CSS
- 9 IPC command integration tests against in-memory SQLite

### Fixed
- Migration path resolution from `apps/desktop/src-tauri/` depth
- `list_characters` query now JOINs `character_base` for metatype data

## [0.5.0] - 2026-04-12

### Added
- Ledger projection: replays career events against CharacterBase to produce ComputedCharacter
- Handles all event types: karma, nuyen, skill/attribute improvements, gear, contacts, initiation, qualities
- Edition-agnostic projection via `&dyn CharacterRules`
- Full career test: 3 runs with karma/nuyen rewards, improvements, gear purchases

## [0.4.0] - 2026-04-12

### Added
- SR5 rules engine with Priority creation system
- Priority table constants and validation (each level A-E used exactly once)
- SR5 racial limits for all 5 metatypes
- SR5 karma costs (same formulas as SR4)
- SR5 creation validation: priority selection, attribute/skill point budgets, quality limits (25 karma)
- Canonical SR5 Adept test (priority-legal build with Magic 6)

## [0.3.0] - 2026-04-12

### Added
- SR4 rules engine with Build Point creation system
- BP calculation: attributes (10/point), skills (4/point), groups (10/point), qualities, resources (5000 nuyen/BP), contacts
- Karma advancement costs: skill (new_rating x 2), attribute (new_rating x 5)
- Essence calculation with grade multipliers (Standard/Alpha/Beta/Delta/Used)
- SR4 racial limits for all 5 metatypes
- Creation validation: 400 BP budget, attribute bounds, skill caps, quality limits (35 BP), resource cap
- Improvement resolver and modifier stacker in engine modules
- Canonical SR4 Street Samurai test

## [0.2.0] - 2026-04-12

### Added
- Data migration tool (`personafix-migrate`) converting Chummer XML to SQLite
- SR5 parser for Chummer5a data: sourcebooks, metatypes, skills, qualities, weapons, armor, augmentations, spells
- SR4 parser for ChummerGenSR4 data with UUID generation for entries lacking IDs
- DB seed function with transactional bulk inserts
- Schema updated: cost/essence/availability fields are TEXT (Chummer uses formulas)
- 16 parser tests with spot-checks against real Chummer data

## [0.1.0] - 2026-04-11

### Added
- Initial Cargo workspace with `crates/core`, `crates/data`, `crates/migrate`
- Core model types: Character, Attributes, Skills, Qualities, Gear, Magic, Augmentations, Contacts, Priority
- `CharacterRules` trait with empty `SR4Rules` and `SR5Rules` implementations
- Ledger event types (KarmaReceived, GearAcquired, SkillImproved, etc.)
- SQLite schema: game data tables, character/campaign tables, append-only ledger with UPDATE/DELETE triggers
- `GameDataRepository` trait with SQLite implementation stub
- TypeScript type generation via ts-rs
