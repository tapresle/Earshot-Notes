use std::path::Path;

use rusqlite::{Connection, params};

use super::key::DatabaseKey;
use crate::store::{encrypted, migrations};

pub(crate) const SECRET: &str = "xylophonist";

pub(crate) fn key(byte: u8) -> DatabaseKey {
    DatabaseKey::from_bytes([byte; 32])
}

pub(crate) fn fill(conn: &Connection) {
    for meeting in 1..=6i64 {
        conn.execute(
            "INSERT INTO meetings (id, title, created_at, started_at, ended_at)
             VALUES (?1, ?2, ?1, ?1, ?1 + 60000)",
            params![meeting, format!("Meeting {meeting}")],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO notes (meeting_id, body_markdown, updated_at) VALUES (?1, ?2, 0)",
            params![meeting, format!("the {SECRET} takes notes in {meeting}")],
        )
        .unwrap();
        for line in 0..4i64 {
            conn.execute(
                "INSERT INTO transcript_segments (meeting_id, source, start_ms, end_ms, text, heard_text)
                 VALUES (?1, 'them', ?2, ?2 + 900, ?3, NULL)",
                params![meeting, line * 1000, format!("Zürich line {line} of {meeting}")],
            )
            .unwrap();
        }
        let segment = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO summaries (meeting_id, upto_ms, is_final, body_markdown, model_id, created_at)
             VALUES (?1, 4000, 1, ?2, 'example-model', ?1)",
            params![meeting, format!("Summary of {meeting}")],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO chat_messages (meeting_id, role, body_markdown, sources_json, created_at)
             VALUES (?1, 'assistant', 'An answer [S1]', ?2, ?1)",
            params![
                meeting,
                format!(
                    r#"[{{"kind":"transcript","label":"S1","segmentId":{segment},"startMs":3000}}]"#
                )
            ],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO marks (meeting_id, at_ms) VALUES (?1, 2500)",
            [meeting],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO voice_embeddings (segment_id, embedding) VALUES (?1, x'0011ff')",
            [segment],
        )
        .unwrap();
    }
    conn.execute("UPDATE meeting_ids SET last_id = 6", [])
        .unwrap();
    for name in ["b", "a", "c"] {
        conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, 'example')",
            [name],
        )
        .unwrap();
    }
    conn.execute("DELETE FROM settings WHERE key = 'a'", [])
        .unwrap();
    conn.execute("DELETE FROM meetings WHERE id = 3", [])
        .unwrap();
}

pub(crate) fn unencrypted_database(path: &Path) -> Connection {
    let mut conn = Connection::open(path).unwrap();
    conn.pragma_update(None, "journal_mode", "WAL").unwrap();
    conn.pragma_update(None, "foreign_keys", true).unwrap();
    migrations::apply(&mut conn).unwrap();
    fill(&conn);
    conn
}

pub(crate) fn encrypted_database(path: &Path, key: &DatabaseKey) {
    let mut conn = encrypted::connect(path, key).unwrap();
    conn.pragma_update(None, "journal_mode", "WAL").unwrap();
    conn.pragma_update(None, "foreign_keys", true).unwrap();
    migrations::apply(&mut conn).unwrap();
    fill(&conn);
}

pub(crate) fn folder_holds_text(dir: &Path, text: &str) -> bool {
    std::fs::read_dir(dir).unwrap().any(|entry| {
        let path = entry.unwrap().path();
        if path.is_dir() {
            return folder_holds_text(&path, text);
        }
        std::fs::read(path)
            .unwrap()
            .windows(text.len())
            .any(|window| window == text.as_bytes())
    })
}
