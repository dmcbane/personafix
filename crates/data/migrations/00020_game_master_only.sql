-- 1: the players don't know of this character, so the app sends it to nobody.
ALTER TABLE characters ADD COLUMN gm_only INTEGER NOT NULL DEFAULT 0;
