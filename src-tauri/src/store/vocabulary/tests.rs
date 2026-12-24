use std::time::{Duration, Instant};

use super::*;
use crate::store::{NewSegment, Source, TranscriptSegment};

fn ledger(heard_as: &[&str]) -> Vocabulary {
    Vocabulary::new(vec![Term {
        term: "Bluefin Ledger".into(),
        heard_as: heard_as.iter().map(|h| (*h).into()).collect(),
    }])
    .unwrap()
}

fn heard(store: &Store, meeting_id: i64, start_ms: i64, text: &str) -> TranscriptSegment {
    store
        .insert_transcribed_segment(NewSegment {
            meeting_id,
            source: Source::Them,
            start_ms,
            end_ms: start_ms + 1000,
            text: text.into(),
            language: Some("en".into()),
            speaker: None,
        })
        .unwrap()
        .segment
        .unwrap()
}

fn heard_text(store: &Store, id: i64) -> Option<String> {
    store
        .conn()
        .query_row(
            "SELECT heard_text FROM transcript_segments WHERE id = ?1",
            [id],
            |row| row.get(0),
        )
        .unwrap()
}

fn texts(store: &Store, meeting_id: i64) -> Vec<String> {
    store
        .list_segments(meeting_id)
        .unwrap()
        .into_iter()
        .map(|s| s.text)
        .collect()
}

fn found(store: &Store, query: &str) -> Vec<i64> {
    let page = store.search_meetings(query, None, 10).unwrap();
    page.meetings.into_iter().map(|m| m.id).collect()
}

#[test]
fn starts_empty_and_saves_terms() {
    let store = Store::open_in_memory().unwrap();
    assert!(store.vocabulary().unwrap().is_empty());

    store.set_vocabulary(&ledger(&["blue fin ledger"])).unwrap();

    assert_eq!(store.vocabulary().unwrap(), ledger(&["blue fin ledger"]));
}

#[test]
fn corrects_a_new_segment_and_keeps_what_was_heard() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    store.set_vocabulary(&ledger(&["blue fin ledger"])).unwrap();

    let corrected = heard(&store, meeting.id, 0, "Send it to blue fin ledger.");
    let untouched = heard(&store, meeting.id, 1000, "Nothing to fix.");

    assert_eq!(corrected.text, "Send it to Bluefin Ledger.");
    assert_eq!(
        heard_text(&store, corrected.id).as_deref(),
        Some("Send it to blue fin ledger.")
    );
    assert_eq!(heard_text(&store, untouched.id), None);
}

#[test]
fn corrects_past_transcripts_and_undoes_a_removed_mishearing() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    let segment = heard(&store, meeting.id, 0, "Send it to blue fin ledger.");
    heard(&store, meeting.id, 1000, "Nothing to fix.");

    let changed = store.set_vocabulary(&ledger(&["blue fin ledger"])).unwrap();

    assert_eq!(changed, 1);
    assert_eq!(
        texts(&store, meeting.id),
        ["Send it to Bluefin Ledger.", "Nothing to fix."]
    );
    assert_eq!(found(&store, "Bluefin"), vec![meeting.id]);

    let changed = store.set_vocabulary(&ledger(&[])).unwrap();

    assert_eq!(changed, 1);
    assert_eq!(
        texts(&store, meeting.id),
        ["Send it to blue fin ledger.", "Nothing to fix."]
    );
    assert_eq!(heard_text(&store, segment.id), None);
    assert!(found(&store, "Bluefin").is_empty());
}

#[test]
fn leaves_unchanged_segments_alone_when_reapplying() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    store.set_vocabulary(&ledger(&["blue fin ledger"])).unwrap();
    heard(&store, meeting.id, 0, "Send it to blue fin ledger.");

    assert_eq!(
        store.set_vocabulary(&ledger(&["blue fin ledger"])).unwrap(),
        0
    );
}

fn count_segment_updates(store: &Store) {
    store
        .conn()
        .execute_batch(
            "CREATE TEMP TABLE segment_updates (n INTEGER NOT NULL);
                 INSERT INTO segment_updates VALUES (0);
                 CREATE TEMP TRIGGER count_segment_updates
                 AFTER UPDATE ON main.transcript_segments
                 BEGIN UPDATE segment_updates SET n = n + 1; END;",
        )
        .unwrap();
}

fn segment_updates(store: &Store) -> i64 {
    store
        .conn()
        .query_row("SELECT n FROM segment_updates", [], |row| row.get(0))
        .unwrap()
}

#[test]
fn writes_only_the_segments_it_changes() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    heard(&store, meeting.id, 0, "Send it to blue fin ledger.");
    heard(&store, meeting.id, 1000, "Nothing to fix.");
    heard(&store, meeting.id, 2000, "Still nothing to fix.");
    count_segment_updates(&store);

    store.set_vocabulary(&ledger(&["blue fin ledger"])).unwrap();
    assert_eq!(segment_updates(&store), 1);

    store.set_vocabulary(&ledger(&["blue fin ledger"])).unwrap();
    assert_eq!(segment_updates(&store), 1);
}

#[test]
fn refuses_a_vocabulary_saved_in_a_shape_it_cant_read() {
    let store = Store::open_in_memory().unwrap();
    store.set_setting(VOCABULARY, Some("not json")).unwrap();

    assert!(matches!(
        store.vocabulary(),
        Err(StoreError::UnreadableSetting { .. })
    ));
}

#[test]
fn reapplies_to_a_large_archive_quickly() {
    const SEGMENTS: i64 = 360_000;
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Archive").unwrap();
    store
            .conn()
            .execute(
                "WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM n WHERE i + 1 < ?2)
                 INSERT INTO transcript_segments (meeting_id, source, start_ms, end_ms, text)
                 SELECT ?1, 'them', i * 10000, i * 10000 + 10000,
                        CASE WHEN i % 100 = 0
                             THEN 'We moved the quarterly invoices over to blue fin ledger before the review.'
                             ELSE 'We went through the open items and agreed on owners for each of them today.'
                        END
                 FROM n",
                params![meeting.id, SEGMENTS],
            )
            .unwrap();

    let started = Instant::now();
    let changed = store.set_vocabulary(&ledger(&["blue fin ledger"])).unwrap();
    let elapsed = started.elapsed();

    assert_eq!(changed, (SEGMENTS / 100) as usize);
    assert!(
        elapsed < Duration::from_secs(60),
        "reapplying took {elapsed:?}"
    );
}

#[test]
fn counts_the_lines_and_meetings_a_vocabulary_would_change_without_a_write() {
    let store = Store::open_in_memory().unwrap();
    for title in ["One", "Two", "Three"] {
        store.create_meeting(title).unwrap();
    }
    heard(&store, 1, 0, "Open blue fin ledger.");
    heard(&store, 1, 2_000, "The blue fin ledger is late.");
    heard(&store, 2, 0, "Close blue fin ledger.");
    heard(&store, 3, 0, "Nothing here.");

    let effect = store
        .vocabulary_effect(&ledger(&["blue fin ledger"]))
        .unwrap();

    assert_eq!(
        effect,
        VocabularyEffect {
            lines: 3,
            meetings: 2
        }
    );
    assert_eq!(texts(&store, 2), ["Close blue fin ledger."]);
    assert!(store.vocabulary().unwrap().is_empty());
}

#[test]
fn adding_a_mishearing_corrects_every_meeting_and_later_lines() {
    let store = Store::open_in_memory().unwrap();
    store.create_meeting("One").unwrap();
    store.create_meeting("Two").unwrap();
    store.set_vocabulary(&ledger(&["bluefinn ledger"])).unwrap();
    heard(&store, 1, 0, "Open blue fin ledger.");
    heard(&store, 2, 0, "Close blue fin ledger.");

    let changed = store
        .add_mishearing("Bluefin Ledger", "blue fin ledger")
        .unwrap();
    heard(&store, 2, 5_000, "Blue fin ledger again.");

    assert_eq!(changed, 2);
    assert_eq!(texts(&store, 1), ["Open Bluefin Ledger."]);
    assert_eq!(
        texts(&store, 2),
        ["Close Bluefin Ledger.", "Bluefin Ledger again."]
    );
    assert_eq!(
        store.vocabulary().unwrap(),
        ledger(&["bluefinn ledger", "blue fin ledger"])
    );
}

#[test]
fn a_refused_mishearing_changes_nothing() {
    let store = Store::open_in_memory().unwrap();
    store.create_meeting("One").unwrap();
    store.set_vocabulary(&ledger(&["blue fin"])).unwrap();
    heard(&store, 1, 0, "Open data.");

    let error = store.add_mishearing("Dana", "blue fin").unwrap_err();

    assert!(matches!(error, TeachError::Vocabulary(_)));
    assert_eq!(store.vocabulary().unwrap(), ledger(&["blue fin"]));
    assert_eq!(texts(&store, 1), ["Open data."]);
}
