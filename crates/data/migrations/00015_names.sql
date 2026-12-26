-- What entries of the catalogue are called in other languages. Only for showing: everything else
-- goes by the English name.
CREATE TABLE names (
    language TEXT NOT NULL,
    edition TEXT NOT NULL,
    -- As in the catalogue. Those within other entries have one of their own, such as 'skills/specs'.
    kind TEXT NOT NULL,
    english TEXT NOT NULL,
    shown TEXT NOT NULL,
    PRIMARY KEY (language, edition, kind, english)
) WITHOUT ROWID;
