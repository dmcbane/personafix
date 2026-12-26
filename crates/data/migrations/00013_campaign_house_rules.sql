-- The house rules new characters of a campaign start with, as in build_json. NULL: the book's.
ALTER TABLE campaigns ADD COLUMN house_json TEXT;
