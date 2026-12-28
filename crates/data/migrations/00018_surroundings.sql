-- What changes the dice of everybody in a campaign now, such as darkness.
CREATE TABLE surroundings (
    campaign_id TEXT PRIMARY KEY REFERENCES campaigns(id) ON DELETE CASCADE,
    surroundings_json TEXT NOT NULL
);
