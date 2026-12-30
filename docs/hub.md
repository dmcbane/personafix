# The online hub

A hub is a small server that a group runs for itself. Players send a character there, and decide
whether only the game master or the whole group may read it. There is no server of ours, and nobody
needs a hub: without one, the app never uses the network.

**A hub holds copies to read, not the characters themselves.** The real one stays in a campaign file on somebody's computer, see
[Where characters live](characters-and-files.md). Joining a hub isn't joining a campaign, and nobody can change a character there.

## What you should know first

- **Whoever runs the server can read everything that is sent to it.** The connection is encrypted,
  the server's files aren't. Only join a hub of somebody you trust with that.
- **Copies of the server's files are beyond the app.** What you delete is gone from the server's
  files at once, but not from a backup that somebody made before.
- Whoever may read a character can keep what they have seen.
- Only a click on "Send it as shown" sends a character. Later changes stay with you until you click again.

What is sent is the character sheet as it is now, with your names for things and the names of your
contacts. Your campaign file and the history of karma and nuyen with its reasons are never sent,
nor are plugin data, house rules and files of custom data. **But what a thing from custom data says on the
sheet is sent like everything else there:** its name, category and values, what a bonus depends on, what
a mentor gives and takes, and how a tradition or critter works. Three things are sent only if you say so, for each
character:

| Choice | What it adds |
|---|---|
| Notes | Your notes about the character and people, those about things that came from Chummer, where things are stored, what your contacts are like, and the calendar. Notes that you write on a thing in the app aren't on the sheet and are never sent |
| Description and background | Also concept, looks, alias, group and the player's name |
| Portrait | The main one, without the place and time that a photo's file can have, and without its color profile, so colors can look a little different. A photo that lies on its side in its file may then be shown that way |

Before you send it, the app shows it as the others will see it, and the whole text of what is sent.

## For players

You find all of this under "Online hubs…" on the home screen.

1. **Join.** The game master sends you an invitation, one long line that starts with `personafix-hub:`.
   Paste it there, and say what the others call you. It works once, on one computer.
2. **Send a character.** Open it in its campaign, and open "Online hubs" further down. "Look and send…"
   shows the pages as others will see them. Tick what else is to go along, then "Send it as shown". At
   first only you, the game master and whoever runs the server can read it.
3. **Share it with the group**, or stop that, in the same place. It also says when the copy there is out
   of date.
4. **Read the others' characters:** "Online hubs…", then "Open" at the hub. You can only read them.
5. **Delete it there** in either place. If you delete the character from the campaign, its copies go,
   too. If the hub is away at that moment, the app says so and keeps a list: "Try again" is under
   "Online hubs…". Nothing is tried again by itself.

If you open a copy or a backup of a campaign's file, or have moved it, its characters aren't taken for
those that were sent. The app shows the copy on the hub and asks whether it is the same character.

A second computer needs an invitation of its own; ask the game master to invite you again. Leaving a hub
deletes all your characters there. "Forget it here" deletes nothing there, and is only for a hub that is
gone.

The game master also sees the group at the hub: who belongs to it and with how many computers, and can
invite, lock out a computer, and remove members.

## Setting up a server

You need a computer that is on while you play or plan; an old laptop is enough. The [releases page](https://github.com/dmcbane/personafix/releases)
has the finished program: `personafix-hub-linux`, `personafix-hub-macos` (Apple chips) and `personafix-hub-windows.exe`. On Linux and
macOS, make it executable with `chmod +x`. If macOS refuses to start it, run `xattr -d com.apple.quarantine personafix-hub-macos` first;
the program isn't signed.

Or build the program there. It needs [Rust](https://rustup.rs/), git and a C compiler (`build-essential` on Debian and Ubuntu, `xcode-select --install` on
macOS, the C++ build tools of Visual Studio on Windows), but neither Node.js nor game data:

```sh
git clone https://github.com/dmcbane/personafix.git
cd personafix
cargo build --release -p personafix-hub
```

The program is then `target/release/personafix-hub`, with `.exe` on Windows. Copy it where you like, or call it with that path. Below it is
only `personafix-hub`.

1. Start it with the address that players will use, which can be a name or number:

   ```
   personafix-hub serve --public 192.168.1.20
   ```

   It makes its own certificate the first time and remembers the address. It uses port 8645 unless
   you add another one to `--listen 0.0.0.0:8645`. It runs until you press Ctrl+C.
2. In another window, make the invitation for the game master:

   ```
   personafix-hub invite-gm
   ```

3. The game master joins with that line in the app, and invites everyone else from there.

An invitation works once and for seven days, and can be taken back. It is a secret until then, so
send it to one person and not to a public channel. It also tells the app how to recognize the server,
so nobody else can pretend to be it.

**Somebody lost the key or has a second computer:** the game master makes an invitation for that
member. With it, the same characters are theirs again. The game master can revoke the lost key. That
also ends the invitations that were made with it.
Whoever uses such an invitation is that member for the hub, and can change and delete the member's
copies there. So the players also trust the game master with that; their own files aren't touched.
**The game master lost the key:** whoever runs the server calls `invite-gm` again.
This always works, and ends all earlier invitations for the game master. **If the key may be in wrong
hands**, such as with a stolen laptop, use `personafix-hub invite-gm --revoke-keys`: it also ends all keys
that the game master has, and the invitations made with them. Other members are not touched, so look
through the list of members afterwards for somebody who shouldn't be there.

**Removing a member deletes that member's characters on the hub**, and so does leaving it.

### From outside the home network

The easiest and safest way is a VPN such as WireGuard or Tailscale between the computers of the
group. Use the server's address inside the VPN for `--public`; nobody else can reach it then.

Without a VPN, tell your router to pass TCP port 8645 on to the computer with the server ("port
forwarding"), and give your address on the internet as `--public`, better a name from a dynamic DNS
service if the number changes. Everybody on the internet can then knock at the server. It answers
nobody without a key and slows down those who guess, but keep it up to date. Some internet providers
don't let anybody in from outside; then only a VPN helps.

If the address or the certificate changes, start the server with the new `--public`. The game master
needs a new line from `invite-gm`, and then invites every member again as somebody who comes back.
The app shows the new place as another hub at first. When you have asked the game master, tell the app
that it replaces the old one; your characters there are then known again.

### With a certificate of your own

If you have a domain, give the server its certificate with
`--certificate fullchain.pem --key privkey.pem`, and start it again when they are renewed. Or let a
web server on the same computer handle that, and start the hub with `--behind-proxy`. The hub then
listens to this computer only, without encryption. The web server has to set `X-Forwarded-For`
itself, so that each address is counted apart. Without that the hub refuses every request, and
says so in its window. Invitations then tell the app to trust what the
player's computer trusts.

### Files and backup

Everything is in one folder: `~/.local/share/personafix-hub` on Linux, `%APPDATA%\personafix-hub` on
Windows, `~/Library/Application Support/personafix-hub` on macOS, or the one after `--data`. To make
a backup, stop the server and copy the folder. Keep the copy as safe as the server: it has all
characters and the key of the certificate. On Linux and macOS the server refuses to start if other
users of the computer can open the folder, and says how to change that. On Windows it can't see that. A
folder inside your own user folder, such as the usual one, is closed to others; if you choose another one
with `--data`, close it yourself. The server warns you about that when it starts.

The names and lists are in `hub.db`, and the content of each character is a file in `characters`. When
something is deleted or replaced, its file is removed and the database is written anew, so that nothing
of it stays in the server's files. What a disk keeps of removed files until it writes over them, and
copies that a file system makes by itself, are beyond the server: encrypt the disk if that matters to you.

If `certificate.pem` or its key is broken, the server says so and doesn't start. Copy both back from the
backup. If you delete both, the server makes a new certificate, and everybody has to be invited again.

To update the server, replace the program. To end a hub, delete the folder.

### Limits

50 members, 50 open invitations, 50 characters and 100 MB for each member, 12 MB for a character,
120 requests a minute with one key, and 300 from one address without a valid one. After 20 wrong keys or
codes in ten minutes an address has to wait before it can join; those there who have a key don't. At
the same time there can be 100 connections with a key and 100 without, 20 of them from one address or with
one key. When there are more without a key, the oldest of them is cut off. Of large characters three are sent at a time, one with each key; others wait. Whoever sends or
takes nothing for 20 seconds is cut off, and so is somebody without a key after 10 seconds.

## For developers

`crates/hub` has the protocol, the server and its command line. The app uses only the protocol from
it. The app's part is `apps/desktop/src-tauri/src/hub`.

### Protocol

JSON over HTTPS (HTTP/1.1), all below `/v1`. The key goes along as `Authorization: Bearer …`. An error
is `{"code": "…"}`, and the app has the words for it.

| Request | For | |
|---|---|---|
| `POST /join` | anybody with a code | gives a key |
| `GET /me`, `DELETE /me` | everybody | who I am; leave |
| `GET /members`, `DELETE /members/{id}`, `DELETE /keys/{id}` | game master | |
| `GET`, `POST /invitations`, `DELETE /invitations/{id}` | game master | |
| `GET /characters` | everybody | those I may see |
| `GET /characters/{id}` | who may see it | |
| `PUT /characters/{id}` | owner | a new one, or as it is now |
| `DELETE /characters/{id}` | owner | for ever, also if it never came |
| `PUT /characters/{id}/shared` | owner | `{shared, revision}` |

The app chooses a character's id, 256 random bits in hexadecimal, so both requests can be sent again
whenever an answer is lost. The server remembers the hash of each deleted id as long as its member is
there, and answers a `PUT` that comes late with `deleted`. It also remembers the hashes of the keys of
members who are gone: only their own app is told `no_member`, and then knows that nothing is left.
Each upload of a character has a higher `revision`, and so has each time that it is shared or no longer
shared. What comes after something newer is refused as `older`. Without that, notes that the player has
just taken out again could come back, or the group could see a character again that is no longer shared.
An upload also says whether the group can see the copy, as the player was told (`shared`, false for a new
one). If that is wrong by now, since it was shared from another computer, nothing is stored and the answer
is `shared_changed`. So nothing that is meant for the game master alone goes to the whole group.
If another computer of the same player has a clock that is ahead, the app asks the hub for the last
revision and goes one higher.
A revoked key is `no_key`, as the characters are still there.

A character that somebody may not see is answered like one that its owner has deleted, and for reading
and sharing also like one that was never there. A `PUT` or `DELETE` with an id that was never used works,
so whoever knows an id, from the time when it was shared, can tell that it was used, but not whether it
is still there. The server keeps SHA-256
of keys and codes, never themselves, and knows of a character only its name, edition, format, size
and times. The rest is a text to it.

That text is a snapshot (`hub/snapshot.rs`): the sheet's `Document`, made by the lists in
`crates/core/src/sheets/shared.rs`. Its texts are kept as `Phrase`s, parts such as words, names of the
game data and sentences, so that everybody reads it in their own language without the owner's game
data. A new section, or a new field of the details or of a contact, is not in it until it is added to
the lists. An app shows no character with a section that it doesn't know, so a new one makes `FORMAT` go up. Other fields come along if the sheet shows them in one of those sections:
`only_what_is_allowed_gets_into_an_upload` fails when that brings in a text that isn't on its list. If older apps can't read a change, `FORMAT` goes
up, and they tell the player to update. What others send has limits in both files.

Reading a snapshot and laying out its pages is done by a second process of the app (`hub/viewer.rs`),
one at a time. It gets the content and gives back the pages, and ends after 20 seconds, when its view is
closed, and on Linux and Windows when it takes more than 1.5 GB of memory.

The server looks for the key in the database when a request begins, and again in the transaction of each
change, so a key that is revoked in between changes nothing. Bodies and answers have no fields that the
other side doesn't know: they are refused, as a parser would otherwise keep them in memory. So a new field
needs a new version of the protocol, and `/v2`.

The app keeps one record for each copy: hub, id, where it came from, name, and whether it is wanted or to
be deleted. It is on the disk before the first byte is sent. It only goes when the hub answers that the
copy or the member is gone, or when the player gives it up.

Where it came from is the campaign's id, the path of its file and the character's id. Campaign files get
copied and passed around, and anybody can make one with the ids of another. So a character of another
file never changes, updates or deletes a copy by itself: the player is asked.

What is to be deleted is `Marked` first and `Deleting` from the moment before the hub is asked. There is
one way back from `Marked`: if a character couldn't be deleted from its file, the copies that were marked
for it are wanted again. There is none from `Deleting`. An action that changes something at a hub holds the lock file of that hub, which also
keeps other windows and other running apps waiting. `hub/never_forgotten.rs` compares the records with
the server's database after lost connections, answers that are lost or come late, files that can't be
written, actions at the same time, and an app that ends at any moment.

### Commands of the app

All ids of hubs and characters are texts. `share` is `{notes, description, portrait}`. The app keeps
what it knows in its data folder under `hub`: `hubs.json`, and `keys.json` for this user only. No
command ever returns a key.

| Command | |
|---|---|
| `hub_list()` | The hubs, each with `me`, how many `copies` this computer has sent there or tried to, and how many deletions are `pending` |
| `hub_join(invitation, name, hubName)` | The hub. The same member at the same address with the same certificate gets a new key for the hub that is known. Everything else is another hub, and no known one is changed |
| `hub_replace(old, new)` | For a hub with a new address or certificate. `new.may_replace` has the ids of those that say that the player is the same member. Anybody's server can say so, so show both addresses and do this only after a clear yes. `old` is then forgotten, and its copies belong to `new`. A character can have two copies at one hub after this: show both |
| `hub_rename(hub, name)` | What the player calls it |
| `hub_leave(hub)` | Deletes one's characters there and the membership. Warn first. If the server is away, the hub stays in the list with its copies as `pending`: leave again later |
| `hub_forget(hub)` | Only here, if the server is gone or the key lost. **What is there stays there**, and the app no longer knows of it: say so first, with the number of `copies` and `pending` |
| `hub_members(hub)` | For game masters: `members`, and `this_computer`, the id of its key |
| `hub_remove_member(hub, member)`, `hub_revoke_key(hub, key)` | For game masters. Say before removing that the member's `characters` are deleted. The key of this computer can't be revoked |
| `hub_invite(hub, member)`, `hub_invitations(hub)`, `hub_take_back_invitation(hub, id)` | `member`: `null`, or the id of one who comes back |
| `hub_copies(characterId)` | The last `share`, `elsewhere` (copies that were sent from another file for a character with the same id, each with its `file`), and the `copies` of a character with `out_of_date`. `uploaded` is `null` if no upload came through for sure: the copy may be there or not. `shared` is what this computer knows, and true if the group may see it. Asks no server, so what was done from another computer only shows here after `hub_characters` or a refused upload |
| `hub_adopt(characterId, hub, id)` | One of `elsewhere` is this character's from now on. Only after a clear yes |
| `hub_look(characterId, share, language, paper)` | What would be sent: `preview` as pages, `content` as text, and `print` |
| `hub_upload(to, characterId, share, print)` | Sends exactly what was looked at, or refuses if the character has changed since. `to` is what the screen shows: `{hub, id, shared}`. `id`: the copy that is replaced, and no other; `null` for a new one, which is refused if there is one already. `shared`: whether the group reads it. After an error, ask `hub_copies` again and show who can read it |
| `hub_share(hub, id, shared)` | `id` is the hub's, from the copies or the list |
| `hub_characters(hub)` | Those the player may see. `character`: the app's own id, if it was sent from here. `newer`: this app can't open it |
| `hub_open(hub, id, language, paper, view)`, `hub_close(view)` | `about` and `preview`. It may take a while, so close it when nobody waits any more. `view` is any text that is new each time. Opening another one ends the one before |
| `hub_delete(hub, id, name)` | Only for one's own. Returns the copies that are **still there**, with `why`. Empty: all are gone |
| `hub_to_go(characterId)` | What to say before a character is deleted: `own` copies, which go with it, and those from `elsewhere`, which only go if the player ticks them |
| `delete_character(characterId, also)` | Deletes it from the campaign for good, and waits for no hub. `also`: the ticked ones as `{hub, id}`. `copies` are those that are now to be deleted: give them to `hub_retry`. `note`: what couldn't be cleaned up |
| `hub_pending()`, `hub_retry(only)`, `hub_give_up(hub, id)` | Those copies later: the list, another try for all of them or `only` some (`[{hub, id}]`), and leaving one on the hub although it may still be there. Nothing is tried without a click. A `hub_name` of "?" is a hub that the app doesn't know |

`share` is remembered for the character and not for each hub: after sending notes to one hub, the
copy at another counts as out of date, and updating it with the same choice sends them there, too. So
show the choice whenever something is sent.

Kinds of errors that a screen may treat apart: `hub_away`, `hub_stranger` (another certificate, nothing
was sent), `hub_no_key` (offer to enter a new invitation, or to forget the hub), `hub_no_member` (the player
was removed, and the characters with them; `hub_leave` clears it away), `hub_shared_changed` (nothing was sent, as others can read the copy than the
screen said; the record is right now), `hub_deleted` (from another
computer; the next upload makes a new copy), `hub_not_there`, `hub_newer`, `hub_odd`, `hub_too_much` (the app
gave up on showing it), and `hub_refused` for the rest. Each has a text for the player.

An action waits while another one at the same hub is still running, such as an upload over a slow line.

Names from a hub are other people's text: show them as text, never as HTML. Pages are SVG pictures,
shown like those of the sheet view.
