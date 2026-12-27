# The game data was deleted while it was read

**Symptom.** The browser scenario `hub` failed about every second time with "unable to open database file" (code 14),
in place of the reason why a hub's copies couldn't be deleted. It had passed for a long time.

**Root cause.** Tables with house rules read a copy of the game data in a temporary folder. The page asks for the game
data whenever it is loaded. Each time that threw away all the copies with their folders, although it was the same
file. A request that had begun before still had the pool, and its next connection found no file.

**Fix.** `set_game_data` keeps the copies when the file is the same one (path, length and time). When it is another,
and when there are too many copies, a copy's pool is closed before its folder is deleted (`Layer::leave`).
`strace -f -e trace=openat,unlinkat` showed at once which file it was.
