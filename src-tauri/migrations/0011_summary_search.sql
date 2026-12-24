CREATE VIRTUAL TABLE summaries_fts USING fts5 (
    body_markdown,
    content = 'summaries',
    content_rowid = 'id',
    tokenize = 'unicode61 remove_diacritics 2'
);

INSERT INTO summaries_fts (summaries_fts) VALUES ('rebuild');

CREATE TRIGGER summaries_fts_insert AFTER INSERT ON summaries BEGIN
    INSERT INTO summaries_fts (rowid, body_markdown) VALUES (new.id, new.body_markdown);
END;

CREATE TRIGGER summaries_fts_delete AFTER DELETE ON summaries BEGIN
    INSERT INTO summaries_fts (summaries_fts, rowid, body_markdown)
    VALUES ('delete', old.id, old.body_markdown);
END;

CREATE TRIGGER summaries_fts_update AFTER UPDATE OF body_markdown ON summaries BEGIN
    INSERT INTO summaries_fts (summaries_fts, rowid, body_markdown)
    VALUES ('delete', old.id, old.body_markdown);
    INSERT INTO summaries_fts (rowid, body_markdown) VALUES (new.id, new.body_markdown);
END;
