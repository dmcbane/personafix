-- What a plugin keeps about a character. It stays when the plugin isn't there.
CREATE TABLE plugin_data (
    character_id TEXT NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    plugin_id TEXT NOT NULL,
    -- The plugin's, to tell the player whose data this is.
    name TEXT NOT NULL,
    data_json TEXT NOT NULL,
    PRIMARY KEY (character_id, plugin_id)
);
