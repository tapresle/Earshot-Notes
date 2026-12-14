CREATE TABLE voice_embeddings (
    segment_id INTEGER PRIMARY KEY REFERENCES transcript_segments (id) ON DELETE CASCADE,
    embedding  BLOB    NOT NULL
);

ALTER TABLE transcript_segments ADD COLUMN voice_group INTEGER;

ALTER TABLE meetings ADD COLUMN voice_groups_error TEXT;
