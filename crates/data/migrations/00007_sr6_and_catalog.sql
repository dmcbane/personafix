-- Allow SR6 as an edition, and add the generic catalogue.
--
-- SQLite cannot alter a CHECK constraint, and rebuilding campaigns/characters would break the
-- foreign keys pointing at them. Swapping the column keeps every row and reference intact.

ALTER TABLE sourcebooks ADD COLUMN edition_new TEXT NOT NULL DEFAULT 'SR4' CHECK (edition_new IN ('SR4', 'SR5', 'SR6'));
UPDATE sourcebooks SET edition_new = edition;
ALTER TABLE sourcebooks DROP COLUMN edition;
ALTER TABLE sourcebooks RENAME COLUMN edition_new TO edition;

ALTER TABLE metatypes ADD COLUMN edition_new TEXT NOT NULL DEFAULT 'SR4' CHECK (edition_new IN ('SR4', 'SR5', 'SR6'));
UPDATE metatypes SET edition_new = edition;
ALTER TABLE metatypes DROP COLUMN edition;
ALTER TABLE metatypes RENAME COLUMN edition_new TO edition;

ALTER TABLE skills_data ADD COLUMN edition_new TEXT NOT NULL DEFAULT 'SR4' CHECK (edition_new IN ('SR4', 'SR5', 'SR6'));
UPDATE skills_data SET edition_new = edition;
ALTER TABLE skills_data DROP COLUMN edition;
ALTER TABLE skills_data RENAME COLUMN edition_new TO edition;

ALTER TABLE qualities ADD COLUMN edition_new TEXT NOT NULL DEFAULT 'SR4' CHECK (edition_new IN ('SR4', 'SR5', 'SR6'));
UPDATE qualities SET edition_new = edition;
ALTER TABLE qualities DROP COLUMN edition;
ALTER TABLE qualities RENAME COLUMN edition_new TO edition;

ALTER TABLE weapons ADD COLUMN edition_new TEXT NOT NULL DEFAULT 'SR4' CHECK (edition_new IN ('SR4', 'SR5', 'SR6'));
UPDATE weapons SET edition_new = edition;
ALTER TABLE weapons DROP COLUMN edition;
ALTER TABLE weapons RENAME COLUMN edition_new TO edition;

ALTER TABLE armor ADD COLUMN edition_new TEXT NOT NULL DEFAULT 'SR4' CHECK (edition_new IN ('SR4', 'SR5', 'SR6'));
UPDATE armor SET edition_new = edition;
ALTER TABLE armor DROP COLUMN edition;
ALTER TABLE armor RENAME COLUMN edition_new TO edition;

ALTER TABLE gear ADD COLUMN edition_new TEXT NOT NULL DEFAULT 'SR4' CHECK (edition_new IN ('SR4', 'SR5', 'SR6'));
UPDATE gear SET edition_new = edition;
ALTER TABLE gear DROP COLUMN edition;
ALTER TABLE gear RENAME COLUMN edition_new TO edition;

ALTER TABLE augmentations ADD COLUMN edition_new TEXT NOT NULL DEFAULT 'SR4' CHECK (edition_new IN ('SR4', 'SR5', 'SR6'));
UPDATE augmentations SET edition_new = edition;
ALTER TABLE augmentations DROP COLUMN edition;
ALTER TABLE augmentations RENAME COLUMN edition_new TO edition;

ALTER TABLE spells ADD COLUMN edition_new TEXT NOT NULL DEFAULT 'SR4' CHECK (edition_new IN ('SR4', 'SR5', 'SR6'));
UPDATE spells SET edition_new = edition;
ALTER TABLE spells DROP COLUMN edition;
ALTER TABLE spells RENAME COLUMN edition_new TO edition;

ALTER TABLE adept_powers ADD COLUMN edition_new TEXT NOT NULL DEFAULT 'SR4' CHECK (edition_new IN ('SR4', 'SR5', 'SR6'));
UPDATE adept_powers SET edition_new = edition;
ALTER TABLE adept_powers DROP COLUMN edition;
ALTER TABLE adept_powers RENAME COLUMN edition_new TO edition;

ALTER TABLE complex_forms ADD COLUMN edition_new TEXT NOT NULL DEFAULT 'SR4' CHECK (edition_new IN ('SR4', 'SR5', 'SR6'));
UPDATE complex_forms SET edition_new = edition;
ALTER TABLE complex_forms DROP COLUMN edition;
ALTER TABLE complex_forms RENAME COLUMN edition_new TO edition;

ALTER TABLE critter_powers ADD COLUMN edition_new TEXT NOT NULL DEFAULT 'SR4' CHECK (edition_new IN ('SR4', 'SR5', 'SR6'));
UPDATE critter_powers SET edition_new = edition;
ALTER TABLE critter_powers DROP COLUMN edition;
ALTER TABLE critter_powers RENAME COLUMN edition_new TO edition;

ALTER TABLE vehicles ADD COLUMN edition_new TEXT NOT NULL DEFAULT 'SR4' CHECK (edition_new IN ('SR4', 'SR5', 'SR6'));
UPDATE vehicles SET edition_new = edition;
ALTER TABLE vehicles DROP COLUMN edition;
ALTER TABLE vehicles RENAME COLUMN edition_new TO edition;

ALTER TABLE campaigns ADD COLUMN edition_new TEXT NOT NULL DEFAULT 'SR4' CHECK (edition_new IN ('SR4', 'SR5', 'SR6'));
UPDATE campaigns SET edition_new = edition;
ALTER TABLE campaigns DROP COLUMN edition;
ALTER TABLE campaigns RENAME COLUMN edition_new TO edition;

ALTER TABLE characters ADD COLUMN edition_new TEXT NOT NULL DEFAULT 'SR4' CHECK (edition_new IN ('SR4', 'SR5', 'SR6'));
UPDATE characters SET edition_new = edition;
ALTER TABLE characters DROP COLUMN edition;
ALTER TABLE characters RENAME COLUMN edition_new TO edition;

-- Every game-data item with all of its source fields. `kind` is "<file>/<container>",
-- e.g. "armor/armors" and "armor/mods".
CREATE TABLE catalog (
    edition TEXT NOT NULL CHECK (edition IN ('SR4', 'SR5', 'SR6')),
    kind TEXT NOT NULL,
    id TEXT NOT NULL,
    name TEXT NOT NULL,
    category TEXT NOT NULL DEFAULT '',
    source TEXT NOT NULL DEFAULT '',
    page TEXT NOT NULL DEFAULT '',
    data_json TEXT NOT NULL,
    PRIMARY KEY (edition, kind, id)
);
CREATE INDEX idx_catalog_name ON catalog (edition, kind, name);
