-- Metatype limits, metavariant and cost as they were when the character was made, so characters
-- of any metatype in the game data stay valid without that data. NULL: a core metatype from before
-- this column existed.
ALTER TABLE character_base ADD COLUMN racial_limits_json TEXT;
