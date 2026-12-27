use rusqlite::Connection;

use super::*;
use crate::vault::testing::unencrypted_database;

fn two_equal_databases(dir: &tempfile::TempDir) -> (Connection, Connection) {
    (
        unencrypted_database(&dir.path().join("a.db")),
        unencrypted_database(&dir.path().join("b.db")),
    )
}

#[test]
fn equal_databases_have_no_difference() {
    let dir = tempfile::tempdir().unwrap();
    let (original, copy) = two_equal_databases(&dir);

    require_same(&original, &copy).unwrap();
}

#[test]
fn finds_every_kind_of_difference() {
    for change in [
        "UPDATE transcript_segments SET text = text || '.' WHERE id = 7",
        "DELETE FROM notes WHERE meeting_id = 5",
        "INSERT INTO settings (key, value) VALUES ('extra', 'x')",
        "UPDATE settings SET rowid = 99 WHERE key = 'b'",
        "UPDATE summaries SET edited = 1 WHERE id = 2",
        "UPDATE meeting_ids SET last_id = 5",
        "DROP INDEX marks_meeting",
        "DROP TRIGGER IF EXISTS notes_fts_insert; CREATE TABLE extra (id INTEGER)",
        "INSERT INTO notes_fts (rowid, body_markdown) VALUES (77, 'extra')",
        "PRAGMA user_version = 1",
    ] {
        let dir = tempfile::tempdir().unwrap();
        let (original, copy) = two_equal_databases(&dir);

        copy.execute_batch(change).unwrap();

        assert!(
            matches!(
                require_same(&original, &copy),
                Err(CompareError::Different(_))
            ),
            "{change}"
        );
    }
}

#[test]
fn a_difference_names_the_table_and_never_its_content() {
    let dir = tempfile::tempdir().unwrap();
    let (original, copy) = two_equal_databases(&dir);
    copy.execute_batch("UPDATE notes SET body_markdown = 'private words' WHERE meeting_id = 1")
        .unwrap();

    let error = require_same(&original, &copy).unwrap_err().to_string();

    assert!(error.contains("notes"), "{error}");
    assert!(!error.contains("private"), "{error}");
}
