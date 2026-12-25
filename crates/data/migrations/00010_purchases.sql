-- Creation points spent on things no owned item records, such as nuyen.
ALTER TABLE character_base ADD COLUMN purchases_json TEXT;
