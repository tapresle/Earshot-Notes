use super::*;

fn version(conn: &Connection) -> usize {
    let version: i64 = conn
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    version as usize
}

#[test]
fn applies_all_migrations_to_a_new_database() {
    let mut conn = Connection::open_in_memory().unwrap();

    apply(&mut conn).unwrap();

    assert_eq!(version(&conn), MIGRATIONS.len());
}

#[test]
fn is_a_no_op_when_already_current() {
    let mut conn = Connection::open_in_memory().unwrap();
    apply(&mut conn).unwrap();

    apply(&mut conn).unwrap();

    assert_eq!(version(&conn), MIGRATIONS.len());
}

#[test]
fn indexes_meetings_saved_before_search_existed() {
    let mut conn = Connection::open_in_memory().unwrap();
    for sql in &MIGRATIONS[..4] {
        conn.execute_batch(sql).unwrap();
    }
    conn.pragma_update(None, "user_version", 4).unwrap();
    conn.execute_batch(
        "INSERT INTO meetings (id, title, created_at) VALUES (1, 'Kickoff', 0);
             INSERT INTO notes (meeting_id, body_markdown, updated_at) VALUES (1, 'Agenda', 0);
             INSERT INTO transcript_segments (meeting_id, source, start_ms, end_ms, text)
             VALUES (1, 'me', 0, 1000, 'hello there');",
    )
    .unwrap();

    apply(&mut conn).unwrap();

    for (table, word) in [
        ("meetings_fts", "kickoff"),
        ("notes_fts", "agenda"),
        ("transcript_fts", "hello"),
    ] {
        let rowid: i64 = conn
            .query_row(
                &format!("SELECT rowid FROM {table} WHERE {table} MATCH ?1"),
                [word],
                |row| row.get(0),
            )
            .unwrap_or_else(|e| panic!("{table}: {e}"));
        assert_eq!(rowid, 1, "{table}");
    }
}

#[test]
fn indexes_summaries_saved_before_summary_search() {
    let mut conn = Connection::open_in_memory().unwrap();
    for sql in &MIGRATIONS[..10] {
        conn.execute_batch(sql).unwrap();
    }
    conn.pragma_update(None, "user_version", 10).unwrap();
    conn.execute_batch(
        "INSERT INTO meetings (id, title, created_at) VALUES (1, 'Kickoff', 0);
         INSERT INTO summaries (id, meeting_id, upto_ms, is_final, body_markdown, model_id, created_at)
         VALUES (4, 1, 1000, 1, 'Approved the plan', 'test-model', 0);",
    )
    .unwrap();

    apply(&mut conn).unwrap();

    let rowid: i64 = conn
        .query_row(
            "SELECT rowid FROM summaries_fts WHERE summaries_fts MATCH 'approved'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(rowid, 4);
    let body: String = conn
        .query_row("SELECT body_markdown FROM summaries", [], |row| row.get(0))
        .unwrap();
    assert_eq!(body, "Approved the plan");
}

#[test]
fn refuses_a_database_from_a_newer_version() {
    let mut conn = Connection::open_in_memory().unwrap();
    let newer = MIGRATIONS.len() as i64 + 1;
    conn.pragma_update(None, "user_version", newer).unwrap();

    assert!(matches!(
        apply(&mut conn),
        Err(StoreError::SchemaTooNew { found, .. }) if found == newer
    ));
}

#[test]
fn keeps_every_meeting_and_continues_from_its_highest_id() {
    let mut conn = Connection::open_in_memory().unwrap();
    conn.pragma_update(None, "foreign_keys", true).unwrap();
    for sql in &MIGRATIONS[..9] {
        conn.execute_batch(sql).unwrap();
    }
    conn.pragma_update(None, "user_version", 9).unwrap();
    conn.execute_batch(
        "INSERT INTO meetings (id, title, created_at) VALUES (3, 'Kickoff', 0), (7, 'Review', 0);
         INSERT INTO notes (meeting_id, body_markdown, updated_at) VALUES (3, 'Agenda', 0), (7, 'Budget', 0);
         INSERT INTO transcript_segments (meeting_id, source, start_ms, end_ms, text)
         VALUES (7, 'me', 0, 1000, 'hello there');
         INSERT INTO summaries (meeting_id, upto_ms, is_final, body_markdown, model_id, created_at)
         VALUES (7, 1000, 1, 'Approved', 'test-model', 0);
         INSERT INTO chat_messages (meeting_id, role, body_markdown, created_at)
         VALUES (7, 'user', 'Approved?', 0);",
    )
    .unwrap();
    let rows = |conn: &Connection| -> Vec<String> {
        [
            "SELECT group_concat(id || title) FROM meetings",
            "SELECT group_concat(meeting_id || body_markdown) FROM notes",
            "SELECT group_concat(meeting_id || text) FROM transcript_segments",
            "SELECT group_concat(meeting_id || body_markdown) FROM summaries",
            "SELECT group_concat(meeting_id || body_markdown) FROM chat_messages",
        ]
        .iter()
        .map(|sql| conn.query_row(sql, [], |row| row.get(0)).unwrap())
        .collect()
    };
    let before = rows(&conn);

    apply(&mut conn).unwrap();

    assert_eq!(rows(&conn), before);
    assert_eq!(last_meeting_id(&conn), 7);
}

#[test]
fn starts_a_database_without_meetings_at_zero() {
    let mut conn = Connection::open_in_memory().unwrap();

    apply(&mut conn).unwrap();

    assert_eq!(last_meeting_id(&conn), 0);
}

fn last_meeting_id(conn: &Connection) -> i64 {
    conn.query_row("SELECT last_id FROM meeting_ids", [], |row| row.get(0))
        .unwrap()
}

#[test]
fn marks_summaries_saved_before_editing_as_not_edited() {
    let mut conn = Connection::open_in_memory().unwrap();
    for sql in &MIGRATIONS[..12] {
        conn.execute_batch(sql).unwrap();
    }
    conn.pragma_update(None, "user_version", 12).unwrap();
    conn.execute_batch(
        "INSERT INTO meetings (id, title, created_at) VALUES (1, 'Kickoff', 0);
         INSERT INTO summaries (meeting_id, upto_ms, is_final, body_markdown, model_id, created_at)
         VALUES (1, 1000, 1, 'Approved', 'test-model', 0);",
    )
    .unwrap();

    apply(&mut conn).unwrap();

    let row: (String, bool) = conn
        .query_row("SELECT body_markdown, edited FROM summaries", [], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .unwrap();
    assert_eq!(row, ("Approved".into(), false));
}
