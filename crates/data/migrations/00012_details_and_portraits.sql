-- What a character is like beside its numbers, and pictures of it and its contacts.
CREATE TABLE character_details (
    character_id TEXT PRIMARY KEY REFERENCES characters(id) ON DELETE CASCADE,
    details_json TEXT NOT NULL,
    -- Parts of an imported Chummer file that only Chummer needs, for when it is exported again.
    chummer_json TEXT
);

CREATE TABLE portraits (
    id TEXT PRIMARY KEY,
    character_id TEXT NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    -- '': the character itself.
    contact_id TEXT NOT NULL DEFAULT '',
    -- The lowest is the main one.
    position INTEGER NOT NULL,
    media_type TEXT NOT NULL CHECK (media_type IN ('image/png', 'image/jpeg')),
    data BLOB NOT NULL
);
CREATE INDEX portraits_of_character ON portraits(character_id, position);
