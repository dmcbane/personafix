-- The creation rules (method, points, limits) the character was built under. NULL: the edition's
-- standard method, for characters from before this column existed.
ALTER TABLE character_base ADD COLUMN build_json TEXT;
