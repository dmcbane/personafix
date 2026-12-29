-- The name of the build method that new characters of a campaign start with. NULL: the first one.
ALTER TABLE campaigns ADD COLUMN build_method TEXT;
