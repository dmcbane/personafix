# Running a campaign

For the game master: from an empty app to a group at the table. Players have [a guide of their own](player-guide.md).

If personafix isn't running on your computer yet, begin with [Setting up a new machine](setup.md).

## First, decide who keeps the characters

personafix has no shared, live campaign that everybody is connected to. A campaign is one file on one computer,
and whoever has the file has the characters in it. Two ways work well. Choose one and tell the group:

| | **A. Players keep their own** | **B. You keep them all** |
|---|---|---|
| The real character is in | each player's own campaign file | your campaign file |
| Who enters karma, purchases and damage | the player | you |
| How you see a character | as a copy to read, over a [hub](hub.md) or as a printed sheet | open it, it is yours |
| Your game master's screen | you type a character's numbers for a fight; damage there isn't the character's | works out everything, and damage is the character's own |
| Players need | the app, with game data | nothing, or the app to build a character once |
| Good for | groups who play online or where everybody has a laptop | one computer at the table |

You can change later: [moving a character](characters-and-files.md#moving-a-character) takes a minute. What you
shouldn't do is keep the same character up to date in two places. Nothing merges them again.

## 1. Make the campaign

1. On the home screen, under **New Campaign**, enter a name and choose the edition: SR4, SR5 or SR6. The edition can't
   be changed later, and all characters of the campaign have it.
2. Click **Create**. The file is kept in the folder that the screen names, and is listed under **Recent** next time.

## 2. Set the table's rules

Do this before anybody makes a character. In the campaign, under **New Character**:

1. Decide on the **Build method** that your table uses, and choose it. What is offered depends on the edition and your game data.
2. Under **House rules**, take one of the sets, or click **New rules…** to choose the books in use, change single
   rules and tick custom data. **Save rules** keeps the set under its name.
3. Click **Use for this campaign**. New characters of this campaign begin with this build method and these rules.

Each character keeps a copy of the rules it was made with. Changing the campaign's rules later doesn't touch
characters that exist. To change one of them, open it and use **Change rules…** in its own **House rules** section.

### Giving players the same start

With way A, every player needs a campaign of their own that begins like yours. A **player package** is one file that does this:

1. Set the build method and the rules, and click **Use for this campaign**.
2. Click **Make a player package…** below the house rules. The app shows what will be in it.
3. Tick **Game data too** if your players have no `game_data.db`. It holds rules data from your books, so only give it to your
   own group. Without it, each player [makes their own](setup.md#2-game-data).
4. Click **Save it…** and send the file, which ends in `.personafix`, to your players in any way you like.

| In the package | Never in it |
|---|---|
| The campaign's name and edition | Characters, also those of the players |
| Build method and house rules | Saved opponents, fights, the place |
| Custom data that these rules use | Notes, pictures, plugins, hubs |
| Game data, if you ticked it | Opponents of the books, and texts read from your PDFs |

You can make one at any time, also in the middle of a campaign. It is made from scratch, so nothing that you prepared
gets into it. **Don't send your own `.srx` file:** that one has everything.

Players [open the package](player-guide.md#1-set-up-your-campaign) on their home screen. If you change the rules
later, packages that you sent don't change: tell your players.

### Characters that the players don't know of

Tick **Game master only** at a character on the campaign's screen. It then has a place of its own in the list, and:

- it can't be sent to a hub or shared there. A copy that is there already stays until you delete it, and the app tells you;
- it isn't printed together with characters that the players know, except in the **Summary for the game master**;
- it doesn't join a fight with **The whole group joins**.

To bring back somebody from a stat block, use [**Make a character of them…**](game-master.md#what-it-reads-and-what-it-changes) on the
game master's screen. Such characters are marked from the start.

Spirits, pets and the like of a marked character are marked with it. The mark isn't a lock: whoever has your campaign file
can read everything.

## 3. Invite the players

You need this only if you want to read each other's characters over the network. Without it, players can send you
a PDF or a JSON file.

**Joining a hub isn't joining a campaign.** A hub is a small server that your group runs. It holds copies of characters
to read, and knows nothing of your campaign file.

1. Somebody in the group [sets up a server](hub.md#setting-up-a-server). It can be you.
2. Whoever runs it calls `personafix-hub invite-gm` and gives you the line that comes out. It starts with `personafix-hub:`.
3. On the home screen, click **Online hubs…**. If a campaign is open, go back with **← Home** first. Paste the line under
   **Join a hub**, enter your name, and click **Join**.
4. Open the hub, and under **The group** click **Invite somebody new**. Copy the line and send it to one player, by a private message.
5. Do that again for each player. An invitation is for one person, works once, and ends after 7 days.

Then send them the [player's guide](player-guide.md).

### Looking after the group

All of this is on the hub's page under **The group**:

| Situation | What to do |
|---|---|
| An invitation went to the wrong person | **Take back**, as long as nobody has used it |
| A player has a second computer, or lost the first | **Invite again** beside their name. It is the same member, with the same characters |
| A computer was lost or stolen | **Lock out…** at that computer. The characters stay |
| Somebody leaves the group | **Remove…**. This deletes their copies on the hub, but not the characters in their own app |

## 4. Get the characters

**Way A, over a hub.** Open the hub from **Online hubs…**. You see characters that are shared with the group, and those
that are private to their player and you. **Read** shows the sheet. It says from which day it is: a copy only changes
when its player sends it again, so ask for a fresh one before a session.

**Way B, in your file.** Build characters with your players, or have them send you what they made: **Import JSON…** takes a
character from another personafix, **Import Chummer…** one from Chummer (SR4 and SR5). From then on yours is the real one.

Critters, spirits and the like are made in the campaign, too, under **New Critter**. They can belong to a character.

## 5. Prepare a session

- **Opponents.** Click **Game master…**, then **New opponent…**. Begin with one of the books, one of your own or somebody new,
  change what you like, and **Save for later** keeps it in the campaign.
- **Prime runners** are characters of the campaign. Tick **On the other side** at them, so that they don't join with the group.
- **Handouts.** **Sheets…** prints several characters at once, or saves them as PDF, HTML or text.

What the lists offer depends on [your game data](setup.md#what-you-get-without-private-files). personafix comes with no opponents, and those for SR4 and
SR5 have to be entered from your own books. The same is true of some IC, team maneuvers and the
modifiers for light and weather. You can always type an opponent or a modifier yourself.

## 6. At the table

Everything is on one screen: **Game master…** in the campaign.

| Part | What it does |
|---|---|
| **The group** | The campaign's characters side by side: Initiative, armor, Edge, dice, and boxes for damage. A click on a box is that character's real damage |
| **The place** | Light, weather, wind, background count, noise, barriers and modifiers of your own. They change the dice of everybody in this campaign file, also on the play screens there |
| **The fight** | Initiative order, passes and rounds for the group, opponents and copies from a hub |

### A fight, step by step

1. Click **The whole group joins**, or add single characters.
2. Add opponents with **New opponent…**. Several of a kind can join at once as a group with one Initiative and shared Edge.
3. With way A, click **From a hub…**, ask the hub, and use **Into the fight…** at each character. Type their numbers from the sheet.
4. Click **Begin, and roll for everybody**. If players roll their own dice, type their scores.
5. Click **Has acted** after each turn. **Go on** begins the next pass or round, and **Take back the last turn** undoes it.
6. Click damage as it happens. Wounds change the order and the dice where the edition says so.
7. **End the fight…** removes the opponents. Damage of your campaign's characters stays.

The fight is saved as you go, so you can close the app in the middle of one.

**For special scenes** there is more on the same screen:

- **A host with IC…** (in SR4, a node): launches IC and keeps marks or alerts.
- **A maneuver…**: tactics of a team, with what they change.
- **A chase…**: ranges, actions and crashes of vehicles in SR4 and SR5. SR6 has no such rules.

[The game master's screen](game-master.md) says which rules each part follows and what is left to you.

### Characters from a hub in a fight

They are copies to read. Damage that you click is only in your fight and is sent to nobody. The player marks it on
their own play screen, where the real character is. **The place** doesn't reach them either: tell them the modifier, or have
them set it in their own campaign under **Game master…**.

## 7. After the session

1. **Rewards.** With way B, open each character and enter karma and nuyen under **Career**. With way A, tell the players; they enter it.
2. **The calendar.** Under **Contacts**, **Calendar** and **Reputation** of a character you can write down the run, so that the app shows what
   fits into the downtime after it.
3. **Fresh copies.** With way A, ask players to update their copies on the hub.
4. **Backup.** Close the app and copy the campaign file. See [backups](characters-and-files.md#backups).
