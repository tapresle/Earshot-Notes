CREATE TABLE meeting_ids (
    last_id INTEGER NOT NULL
);

INSERT INTO meeting_ids (last_id) SELECT COALESCE(MAX(id), 0) FROM meetings;
