-- Opponents that the game master has made or changed, to be used again.
CREATE TABLE opponents (
    campaign_id TEXT NOT NULL REFERENCES campaigns(id) ON DELETE CASCADE,
    id TEXT NOT NULL,
    opponent_json TEXT NOT NULL,
    PRIMARY KEY (campaign_id, id)
);
