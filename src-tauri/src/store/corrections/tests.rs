use std::slice::from_ref;

use super::*;
use crate::store::{NewSegment, NewSummary, Saved, Source};
use crate::vocabulary::{Term, Vocabulary};

fn store() -> Store {
    let store = Store::open_in_memory().unwrap();
    store.create_meeting("Sync").unwrap();
    store
}

fn heard(store: &Store, source: Source, start_ms: i64, text: &str) -> Saved {
    store
        .insert_transcribed_segment(NewSegment {
            meeting_id: 1,
            source,
            start_ms,
            end_ms: start_ms + 4_000,
            text: text.into(),
            language: Some("en".into()),
            speaker: None,
        })
        .unwrap()
}

fn heard_id(store: &Store, source: Source, start_ms: i64, text: &str) -> i64 {
    heard(store, source, start_ms, text).segment.unwrap().id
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

fn texts(store: &Store) -> Vec<String> {
    let segments = store.list_segments(1).unwrap();
    segments.into_iter().map(|s| s.text).collect()
}

fn found(store: &Store, query: &str) -> usize {
    let page = store.search_meetings(query, None, 10).unwrap();
    page.meetings.len()
}

fn corvina(heard_as: &str) -> Vocabulary {
    Vocabulary::new(vec![Term {
        term: "Corvina".into(),
        heard_as: vec![heard_as.into()],
    }])
    .unwrap()
}

#[test]
fn an_edit_reaches_the_transcript_search_and_the_export() {
    let store = store();
    let id = heard_id(&store, Source::Them, 0, "Ask cora vina today.");

    let edited = store
        .edit_segment(id, "Ask Corvina today.")
        .unwrap()
        .segment;

    assert_eq!(edited.text, "Ask Corvina today.");
    assert!(edited.edited);
    assert_eq!(store.list_segments(1).unwrap(), from_ref(&edited));
    assert_eq!(
        store.export_meetings(None).unwrap()[0].segments,
        from_ref(&edited)
    );
    assert_eq!((found(&store, "corvina"), found(&store, "vina")), (1, 0));
}

#[test]
fn an_edit_keeps_the_words_that_were_heard_first() {
    let store = store();
    let id = heard_id(&store, Source::Them, 0, "Ask cora vina today.");

    store.edit_segment(id, "Ask Corvina today.").unwrap();
    store.edit_segment(id, "Ask Corvina tonight.").unwrap();

    assert_eq!(
        heard_text(&store, id).as_deref(),
        Some("Ask cora vina today.")
    );
}

#[test]
fn an_edit_that_changes_nothing_does_not_mark_the_line() {
    let store = store();
    let id = heard_id(&store, Source::Them, 0, "Ask cora vina today.");

    let same = store
        .edit_segment(id, "Ask cora vina today.")
        .unwrap()
        .segment;

    assert!(!same.edited);
    assert_eq!(heard_text(&store, id), None);
}

#[test]
fn a_missing_line_cannot_be_edited() {
    let store = store();

    let error = store.edit_segment(9, "Hello.").unwrap_err();

    assert!(matches!(error, StoreError::SegmentNotFound(9)));
}

#[test]
fn a_vocabulary_change_corrects_other_lines_but_never_an_edited_one() {
    let store = store();
    let edited = heard_id(&store, Source::Them, 0, "Ask cora vina today.");
    heard_id(&store, Source::Them, 10_000, "Then cora vina calls.");
    store
        .edit_segment(edited, "Ask cora vina tonight.")
        .unwrap();

    let changed = store.set_vocabulary(&corvina("cora vina")).unwrap();
    assert_eq!(changed, 1);
    assert_eq!(
        texts(&store),
        ["Ask cora vina tonight.", "Then Corvina calls."]
    );

    store.set_vocabulary(&Vocabulary::default()).unwrap();
    assert_eq!(
        texts(&store),
        ["Ask cora vina tonight.", "Then cora vina calls."]
    );
}

#[test]
fn echo_removal_keeps_an_edited_line_and_removes_an_unedited_echo() {
    let store = store();
    let edited = heard_id(&store, Source::Me, 0, "I'll send the final strings tonight");
    let echo = heard_id(&store, Source::Me, 1_000, "send the final strings tonight");
    store
        .edit_segment(edited, "I'll send the final strings tonight, Ava")
        .unwrap();

    let theirs = heard(
        &store,
        Source::Them,
        500,
        "I'll send the final strings tonight.",
    );

    assert_eq!(theirs.removed, [echo]);
    assert_eq!(theirs.updated, []);
    assert_eq!(
        texts(&store),
        [
            "I'll send the final strings tonight, Ava",
            "I'll send the final strings tonight."
        ]
    );
}

#[test]
fn an_edit_leaves_the_saved_summary_alone() {
    let store = store();
    let id = heard_id(&store, Source::Them, 0, "Ask cora vina today.");
    store
        .insert_summary(NewSummary {
            meeting_id: 1,
            upto_ms: 4_000,
            is_final: true,
            body_markdown: "- Ask cora vina".into(),
            model_id: "model".into(),
        })
        .unwrap();
    let before = store.latest_summary(1).unwrap();

    store.edit_segment(id, "Ask Corvina today.").unwrap();

    assert_eq!(store.latest_summary(1).unwrap(), before);
}

#[test]
fn a_restored_line_has_the_words_that_were_heard() {
    let store = store();
    let id = heard_id(&store, Source::Them, 0, "Ask cora vina today.");
    store.edit_segment(id, "Ask Ava today.").unwrap();

    let restored = store.restore_segment(id).unwrap();

    assert_eq!(restored.text, "Ask cora vina today.");
    assert!(!restored.edited);
    assert_eq!(heard_text(&store, id), None);
    assert_eq!((found(&store, "vina"), found(&store, "ava")), (1, 0));
}

#[test]
fn a_restored_line_follows_the_current_vocabulary_again() {
    let store = store();
    let id = heard_id(&store, Source::Them, 0, "Ask cora vina today.");
    store.edit_segment(id, "Ask Ava today.").unwrap();
    store.set_vocabulary(&corvina("cora vina")).unwrap();

    assert_eq!(
        store.restore_segment(id).unwrap().text,
        "Ask Corvina today."
    );
    store.set_vocabulary(&Vocabulary::default()).unwrap();

    assert_eq!(texts(&store), ["Ask cora vina today."]);
}

#[test]
fn restoring_a_line_without_an_edit_changes_nothing() {
    let store = store();
    store.set_vocabulary(&corvina("cora vina")).unwrap();
    let line = heard(&store, Source::Them, 0, "Ask cora vina today.")
        .segment
        .unwrap();

    assert_eq!(store.restore_segment(line.id).unwrap(), line);
    assert_eq!(
        heard_text(&store, line.id).as_deref(),
        Some("Ask cora vina today.")
    );
}

#[test]
fn a_missing_line_cannot_be_restored() {
    let error = store().restore_segment(9).unwrap_err();

    assert!(matches!(error, StoreError::SegmentNotFound(9)));
}

#[test]
fn a_restore_keeps_a_line_that_echo_removal_skipped() {
    let store = store();
    let id = heard_id(&store, Source::Me, 0, "I'll send the final strings tonight");
    store.edit_segment(id, "Send the strings, Ava").unwrap();
    heard(
        &store,
        Source::Them,
        500,
        "I'll send the final strings tonight.",
    );

    let restored = store.restore_segment(id).unwrap();

    assert_eq!(restored.text, "I'll send the final strings tonight");
    assert_eq!(texts(&store).len(), 2);
}
