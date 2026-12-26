CREATE TABLE settings (
    name  TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE members (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    game_master INTEGER NOT NULL,
    created     INTEGER NOT NULL
);

-- One for each computer of a member.
CREATE TABLE keys (
    id      TEXT PRIMARY KEY,
    member  TEXT NOT NULL REFERENCES members (id) ON DELETE CASCADE,
    hash    BLOB NOT NULL,
    created INTEGER NOT NULL,
    used    INTEGER NOT NULL
);

CREATE TABLE invitations (
    id          TEXT PRIMARY KEY,
    hash        BLOB NOT NULL,
    -- NULL: for somebody new.
    member      TEXT REFERENCES members (id) ON DELETE CASCADE,
    -- The key it was asked for with. NULL: at the server itself.
    made_by     TEXT REFERENCES keys (id) ON DELETE CASCADE,
    game_master INTEGER NOT NULL,
    created     INTEGER NOT NULL,
    expires     INTEGER NOT NULL
);

CREATE TABLE characters (
    -- Chosen by the owner's app.
    id      TEXT PRIMARY KEY,
    owner   TEXT NOT NULL REFERENCES members (id) ON DELETE CASCADE,
    name    TEXT NOT NULL,
    edition TEXT NOT NULL,
    format  INTEGER NOT NULL,
    -- Of the last upload or sharing.
    revision INTEGER NOT NULL,
    shared  INTEGER NOT NULL DEFAULT 0,
    created INTEGER NOT NULL,
    updated INTEGER NOT NULL,
    -- Where the content is, and how long it is.
    file    TEXT NOT NULL,
    bytes   INTEGER NOT NULL
);

-- Ids that a member has deleted, so that an upload that comes late doesn't bring one back.
CREATE TABLE graves (
    -- SHA-256 of the id.
    hash   BLOB NOT NULL,
    member TEXT NOT NULL REFERENCES members (id) ON DELETE CASCADE,
    PRIMARY KEY (hash, member)
) WITHOUT ROWID;
CREATE INDEX graves_member ON graves (member);
-- Keys of members who are gone, so that their apps can be told that nothing is left here.
CREATE TABLE former_keys (
    id   TEXT PRIMARY KEY,
    hash BLOB NOT NULL
);
CREATE INDEX keys_member ON keys (member);
