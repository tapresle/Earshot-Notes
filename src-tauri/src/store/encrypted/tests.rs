use std::path::{Path, PathBuf};

use super::*;
use crate::store::{NewSegment, Source};

const SECRET: &str = "xylophonist";

fn key(byte: u8) -> DatabaseKey {
    DatabaseKey::from_bytes([byte; 32])
}

fn database(dir: &tempfile::TempDir) -> PathBuf {
    dir.path().join("earshot.db")
}

fn save_a_secret_meeting(store: &Store) {
    let meeting = store.create_meeting(SECRET).unwrap().id;
    store
        .insert_transcribed_segment(NewSegment {
            meeting_id: meeting,
            source: Source::Me,
            start_ms: 0,
            end_ms: 1000,
            text: format!("the {SECRET} said so"),
            language: None,
            speaker: None,
        })
        .unwrap();
}

fn holds(path: &Path, text: &str) -> bool {
    let bytes = std::fs::read(path).unwrap();
    bytes
        .windows(text.len())
        .any(|window| window == text.as_bytes())
}

#[test]
fn a_database_opens_again_with_its_key() {
    let dir = tempfile::tempdir().unwrap();
    save_a_secret_meeting(&Store::open(&database(&dir), &key(1)).unwrap());

    let store = Store::open(&database(&dir), &key(1)).unwrap();

    let found = store.search_meetings(SECRET, None, 10).unwrap();
    assert_eq!(found.meetings.len(), 1);
}

#[test]
fn a_different_key_does_not_open_a_database() {
    let dir = tempfile::tempdir().unwrap();
    save_a_secret_meeting(&Store::open(&database(&dir), &key(1)).unwrap());

    let opened = Store::open(&database(&dir), &key(2));

    assert!(matches!(opened.err(), Some(StoreError::KeyDoesNotOpen)));
}

#[test]
fn a_program_without_the_key_cannot_read_a_database() {
    let dir = tempfile::tempdir().unwrap();
    save_a_secret_meeting(&Store::open(&database(&dir), &key(1)).unwrap());

    let read = Connection::open(database(&dir)).unwrap().query_row(
        "SELECT count(*) FROM meetings",
        [],
        |row| row.get::<_, i64>(0),
    );

    assert!(read.is_err());
}

#[test]
fn no_file_holds_readable_text_while_the_database_is_open() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(&database(&dir), &key(1)).unwrap();
    save_a_secret_meeting(&store);

    let log = dir.path().join("earshot.db-wal");
    assert!(std::fs::metadata(&log).unwrap().len() > 0);
    for file in [database(&dir), log] {
        for text in [SECRET, "SQLite format 3", "CREATE TABLE"] {
            assert!(!holds(&file, text), "{} holds {text}", file.display());
        }
    }
}

#[test]
fn the_encryption_uses_the_library_that_comes_with_macos() {
    let dir = tempfile::tempdir().unwrap();
    let conn = connect(&database(&dir), &key(1)).unwrap();

    let provider: String = conn
        .pragma_query_value(None, "cipher_provider", |row| row.get(0))
        .unwrap();

    assert_eq!(provider, "commoncrypto");
}

#[test]
fn an_error_never_shows_the_key() {
    let dir = tempfile::tempdir().unwrap();
    save_a_secret_meeting(&Store::open(&database(&dir), &key(1)).unwrap());

    let error = Store::open(&database(&dir), &key(0xab)).err().unwrap();

    let shown = format!("{error} {error:?}").to_lowercase();
    assert!(!shown.contains("abab"), "{shown}");
}

#[test]
fn the_bundled_license_file_names_these_versions() {
    let dir = tempfile::tempdir().unwrap();
    let conn = connect(&database(&dir), &key(1)).unwrap();
    let cipher: String = conn
        .pragma_query_value(None, "cipher_version", |row| row.get(0))
        .unwrap();
    let cipher = cipher.split(' ').next().unwrap();
    let license = include_str!("../../../resources/licenses/sqlcipher-LICENSE.txt");

    for version in [
        format!("SQLCipher {cipher} "),
        format!("SQLite {} ", rusqlite::version()),
    ] {
        assert!(license.contains(&version), "{version}");
    }
}

#[test]
fn a_read_only_store_reads_what_the_app_saves_while_both_are_open() {
    let dir = tempfile::tempdir().unwrap();
    let app = Store::open(&database(&dir), &key(1)).unwrap();
    let reader = Store::open_read_only(&database(&dir), &key(1)).unwrap();

    save_a_secret_meeting(&app);

    let found = reader.search_meetings(SECRET, None, 10).unwrap();
    assert_eq!(found.meetings.len(), 1);
}

#[test]
fn a_read_only_store_reads_after_the_app_closes() {
    let dir = tempfile::tempdir().unwrap();
    save_a_secret_meeting(&Store::open(&database(&dir), &key(1)).unwrap());

    let reader = Store::open_read_only(&database(&dir), &key(1)).unwrap();

    assert_eq!(reader.list_meetings(None, 10).unwrap().meetings.len(), 1);
}

#[test]
fn a_read_only_store_reads_what_a_crash_left_in_the_log() {
    let dir = tempfile::tempdir().unwrap();
    let after_crash = tempfile::tempdir().unwrap();
    let app = Store::open(&database(&dir), &key(1)).unwrap();
    app.conn()
        .execute_batch("PRAGMA wal_checkpoint(TRUNCATE)")
        .unwrap();
    save_a_secret_meeting(&app);
    for file in ["earshot.db", "earshot.db-wal"] {
        std::fs::copy(dir.path().join(file), after_crash.path().join(file)).unwrap();
    }

    let reader = Store::open_read_only(&database(&after_crash), &key(1)).unwrap();

    assert_eq!(reader.list_meetings(None, 10).unwrap().meetings.len(), 1);
    drop(reader);
    let reopened = Store::open(&database(&after_crash), &key(1)).unwrap();
    assert_eq!(reopened.list_meetings(None, 10).unwrap().meetings.len(), 1);
}

#[test]
fn every_write_through_a_read_only_store_fails() {
    let dir = tempfile::tempdir().unwrap();
    let app = Store::open(&database(&dir), &key(1)).unwrap();
    save_a_secret_meeting(&app);
    let meeting = app.list_meetings(None, 1).unwrap().meetings[0].id;
    let reader = Store::open_read_only(&database(&dir), &key(1)).unwrap();

    let writes: [(&str, Result<(), StoreError>); 7] = [
        ("create", reader.create_meeting("new").map(drop)),
        ("rename", reader.rename_meeting(meeting, "new").map(drop)),
        ("notes", reader.update_notes(meeting, "new").map(drop)),
        ("delete", reader.delete_meeting(meeting)),
        ("record", reader.begin_recording(meeting)),
        ("setting", reader.set_switch("example", true)),
        (
            "raw",
            reader
                .conn()
                .execute_batch("DELETE FROM notes")
                .map_err(Into::into),
        ),
    ];

    for (name, result) in writes {
        let Err(StoreError::Sqlite(error)) = result else {
            panic!("{name} didn't fail with a database error");
        };
        assert_eq!(
            error.sqlite_error_code(),
            Some(ErrorCode::ReadOnly),
            "{name}"
        );
    }
}

#[test]
fn an_unfinished_read_never_blocks_the_app() {
    let dir = tempfile::tempdir().unwrap();
    let app = Store::open(&database(&dir), &key(1)).unwrap();
    app.conn().busy_timeout(std::time::Duration::ZERO).unwrap();
    let reader = Store::open_read_only(&database(&dir), &key(1)).unwrap();
    reader.conn().execute_batch("BEGIN").unwrap();
    assert_eq!(reader.list_meetings(None, 10).unwrap().meetings.len(), 0);

    save_a_secret_meeting(&app);

    assert_eq!(app.list_meetings(None, 10).unwrap().meetings.len(), 1);
    assert_eq!(reader.list_meetings(None, 10).unwrap().meetings.len(), 0);
}
