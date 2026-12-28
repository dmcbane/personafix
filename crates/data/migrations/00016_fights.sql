-- The fight that the game master runs in a campaign. Damage of the campaign's own characters isn't
-- in it: that is with each of them.
CREATE TABLE fights (
    campaign_id TEXT PRIMARY KEY REFERENCES campaigns(id) ON DELETE CASCADE,
    fight_json TEXT NOT NULL
);
