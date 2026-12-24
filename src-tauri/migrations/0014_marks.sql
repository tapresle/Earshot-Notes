CREATE TABLE marks (
    id          INTEGER PRIMARY KEY,
    meeting_id  INTEGER NOT NULL REFERENCES meetings (id) ON DELETE CASCADE,
    at_ms       INTEGER NOT NULL
);

CREATE INDEX marks_meeting ON marks (meeting_id, at_ms);
