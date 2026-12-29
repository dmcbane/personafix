# Where characters live

**The real character is in one campaign file, a `.srx`, on one computer.** Everything else is a copy: what is on a hub, a PDF, a JSON
file, a file for Chummer or a virtual tabletop. Copies never change the real one, and nothing merges two of them.

## Which one counts?

| Where | What it is | Can it be changed? |
|---|---|---|
| The `.srx` file of whoever keeps the character | **The real one**: how it was at creation, and all that has happened since | Yes, in the app |
| A hub | A picture of the sheet on the day it was sent | No. Only its player can replace it, share it or delete it there |
| A game master's fight, for someone from a hub | Numbers that the game master typed, and damage in this fight | Only for that fight |
| A `.json` file | Everything about one character on the day it was saved | It becomes a new character when it is imported |
| `.chum`, `.chum5` | What Chummer can hold | In Chummer; import it as a new character |
| Files for FoundryVTT and Roll20 | What the tabletop's sheet can hold | There, but nothing comes back |
| PDF, HTML, text | A sheet to read | No |

So agree on one keeper for each character: the player, or the game master. [Running a campaign](campaign-guide.md#first-decide-who-keeps-the-characters)
compares both.

## What is in a campaign file

A `.srx` has the name and edition of the campaign, its house rules, all its characters with their history, notes and pictures, and what belongs
to the game master: saved opponents, a running fight and the place. **Anybody who gets the file can read all of that**, so a game master
shouldn't send their own file to players once the campaign has begun.

It doesn't have the game data, custom data folders, plugins, or anything about your hubs.

## Where the files are

| System | Folder of the app |
|---|---|
| Linux | `~/.local/share/personafix/` |
| macOS | `~/Library/Application Support/personafix/` |
| Windows | `%APPDATA%\personafix\` |

| In it | What |
|---|---|
| `campaigns/` | Campaigns that you made here. The files have long random names; **Recent** on the home screen shows which is which |
| `house_rules.json`, `kits.json` | Sets of house rules and kits that you saved |
| `game_data.json` | Where the `game_data.db` is that you chose last |
| `campaign_game_data.json` | Which game data each campaign uses |
| `game_data/` | Game data that came with player packages |
| `custom_data.json` and folders beside it | Custom data |
| `plugins` files and folders | Plugins, and where they are switched on |
| `hub/` | The hubs you belong to, and **your keys**. Don't give this folder to anybody |

A campaign file can be anywhere. **Open...** uses it where it is, and doesn't copy it.

The server of a hub keeps [its own folder](hub.md#files-and-backup) on the computer where it runs.

## Backups

1. Close the app.
2. Copy the `.srx` files somewhere else.

**↓ JSON** saves a single character. To get a file back, use **Open...** for a campaign and **Import JSON…** for a character. A backup on the hub
isn't possible: a copy there can't be turned into a character again.

## Moving a character

To give a character to somebody else, or to another campaign of the same edition:

1. Open it and click **↓ JSON**.
2. In the other campaign, click **Import JSON…**.
3. Look it over there, then delete the old one or agree that nobody uses it any more.

The import makes a **new** character. It never updates one that is there, so importing twice gives you two. The hub, too, takes it for a
new one: send it from its new place, and delete the old copy.

Deleting a character with **Delete…** also deletes the copies on hubs that were sent from this file. There is no way back.

## The same campaign on two computers

Move the file, and use only one at a time. Don't open it on two computers at once from a shared or synchronized folder. Two files that have both been
changed can't be put together again.

The app remembers from which file a copy on a hub was sent. After you have moved the file **on the same computer**, it shows the copy and asks whether it is the same
character. Say yes if you moved the file yourself, and never for a file that somebody sent you. Another computer doesn't know of the copies that were sent from the first:
send the character from there as a new one, and delete the old copy under **Online hubs…**.

## Moving to a new computer

1. [Set up personafix](setup.md) there, with its game data.
2. Close the app on both. Copy the folder of the app from the old computer, but **leave out `hub/`**.
3. Open each campaign with **Open...**. The list under **Recent** still has the old places, which can differ.
4. Folders with custom data that were elsewhere on the old computer say **Not on this computer**. Copy them and add them again in the house rules.
5. For each hub, ask the game master to use **Invite again** beside your name, and join with that line. The old computer can then be locked out.
6. Send your characters to the hub from the new computer. It takes them for new ones. Then open the hub under **Online hubs…**, and use **Delete there…** at the old copies:
   they say **Not sent from this computer.**
7. When all is there, stop using the files on the old computer.
