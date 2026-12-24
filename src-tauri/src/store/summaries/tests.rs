use super::*;
use crate::store::{NewSegment, Source};

fn summary(meeting_id: i64, body: &str, is_final: bool) -> NewSummary {
    NewSummary {
        meeting_id,
        upto_ms: 60_000,
        is_final,
        body_markdown: body.into(),
        model_id: "gemma".into(),
    }
}

#[test]
fn returns_the_latest_summary() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    store
        .insert_summary(summary(meeting.id, "so far", false))
        .unwrap();
    let last = store
        .insert_summary(summary(meeting.id, "final", true))
        .unwrap();

    assert_eq!(store.latest_summary(meeting.id).unwrap(), Some(last));
}

#[test]
fn returns_none_before_any_summary() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();

    assert_eq!(store.latest_summary(meeting.id).unwrap(), None);
}

#[test]
fn rejects_a_summary_for_a_missing_meeting() {
    let store = Store::open_in_memory().unwrap();

    assert!(matches!(
        store.insert_summary(summary(9, "x", true)),
        Err(StoreError::MeetingNotFound(9))
    ));
}

#[test]
fn deleting_a_meeting_deletes_its_summaries() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    store
        .insert_summary(summary(meeting.id, "x", true))
        .unwrap();

    store.delete_meeting(meeting.id).unwrap();

    assert_eq!(store.latest_summary(meeting.id).unwrap(), None);
}

struct Edited {
    store: Store,
    meeting_id: i64,
    original: Summary,
}

fn with_summary(body: &str) -> Edited {
    let store = Store::open_in_memory().unwrap();
    let meeting_id = store.create_meeting("Sync").unwrap().id;
    let original = store
        .insert_summary(summary(meeting_id, body, true))
        .unwrap();
    Edited {
        store,
        meeting_id,
        original,
    }
}

fn summary_count(store: &Store) -> i64 {
    store
        .conn()
        .query_row("SELECT COUNT(*) FROM summaries", [], |row| row.get(0))
        .unwrap()
}

#[test]
fn an_edit_becomes_the_newest_summary() {
    let Edited {
        store,
        meeting_id,
        original,
    } = with_summary("Ava ships");

    let edited = store
        .edit_summary(meeting_id, original.id, "Ben ships")
        .unwrap();

    assert_eq!(edited.body_markdown, "Ben ships");
    assert!(edited.edited);
    assert!(!original.edited);
    assert_eq!(edited.upto_ms, original.upto_ms);
    assert_eq!(edited.is_final, original.is_final);
    assert_eq!(edited.model_id, original.model_id);
    assert_eq!(store.latest_summary(meeting_id).unwrap(), Some(edited));
}

#[test]
fn an_edit_that_changes_nothing_saves_nothing() {
    let Edited {
        store,
        meeting_id,
        original,
    } = with_summary("Ava ships");

    let kept = store
        .edit_summary(meeting_id, original.id, "Ava ships")
        .unwrap();

    assert_eq!(kept, original);
    assert_eq!(summary_count(&store), 1);
}

#[test]
fn refuses_to_edit_a_summary_that_was_replaced() {
    let Edited {
        store,
        meeting_id,
        original,
    } = with_summary("Ava ships");
    let newer = store
        .insert_summary(summary(meeting_id, "newer", true))
        .unwrap();

    assert!(matches!(
        store.edit_summary(meeting_id, original.id, "Ben ships"),
        Err(StoreError::SummaryReplaced)
    ));
    assert_eq!(store.latest_summary(meeting_id).unwrap(), Some(newer));
}

#[test]
fn an_edit_is_the_newest_summary_after_the_clock_goes_back() {
    let Edited {
        store,
        meeting_id,
        original,
    } = with_summary("Ava ships");
    store
        .conn()
        .execute("UPDATE summaries SET created_at = created_at + 3600000", [])
        .unwrap();

    let edited = store
        .edit_summary(meeting_id, original.id, "Ben ships")
        .unwrap();

    assert_eq!(edited.body_markdown, "Ben ships");
    assert_eq!(store.latest_summary(meeting_id).unwrap(), Some(edited));
}

#[test]
fn search_and_export_use_the_edit() {
    let Edited {
        store,
        meeting_id,
        original,
    } = with_summary("Ava ships");

    store
        .edit_summary(meeting_id, original.id, "Ben ships")
        .unwrap();

    let found = |query: &str| {
        store
            .search_meetings(query, None, 10)
            .unwrap()
            .meetings
            .len()
    };
    assert_eq!(found("Ben"), 1);
    assert_eq!(found("Ava"), 0);
    let exported = store.export_meetings(None).unwrap();
    assert_eq!(
        exported[0].summary.as_ref().unwrap().body_markdown,
        "Ben ships"
    );
}

fn restore(store: &Store, current: &Summary) -> Summary {
    store
        .restore_previous_summary(current.meeting_id, current.id)
        .unwrap()
}

#[test]
fn restores_the_text_before_an_edit_and_the_edit_again() {
    let Edited {
        store,
        meeting_id,
        original,
    } = with_summary("Ava ships");
    let edited = store
        .edit_summary(meeting_id, original.id, "Ben ships")
        .unwrap();
    assert!(edited.can_restore);

    let restored = restore(&store, &edited);

    assert_eq!(restored.body_markdown, "Ava ships");
    assert!(!restored.edited);
    assert!(restored.can_restore);
    assert_eq!(
        store.latest_summary(meeting_id).unwrap(),
        Some(restored.clone())
    );
    let again = restore(&store, &restored);
    assert_eq!(again.body_markdown, "Ben ships");
    assert!(again.edited);
}

#[test]
fn restores_the_edit_that_a_new_summary_replaced() {
    let Edited {
        store,
        meeting_id,
        original,
    } = with_summary("Ava ships");
    let edited = store
        .edit_summary(meeting_id, original.id, "Ben ships")
        .unwrap();
    let newer = store
        .insert_summary(NewSummary {
            upto_ms: 90_000,
            ..summary(meeting_id, "Cara ships", true)
        })
        .unwrap();
    assert!(newer.can_restore);

    let restored = restore(&store, &newer);

    assert_eq!(restored.body_markdown, "Ben ships");
    assert!(restored.edited);
    assert_eq!(restored.upto_ms, edited.upto_ms);
    assert_eq!(summary_count(&store), 4);
}

#[test]
fn has_nothing_to_restore_without_an_edit() {
    let Edited {
        store,
        meeting_id,
        original,
    } = with_summary("Ava ships");
    assert!(!original.can_restore);
    let newer = store
        .insert_summary(summary(meeting_id, "Cara ships", true))
        .unwrap();
    assert!(!newer.can_restore);

    assert!(matches!(
        store.restore_previous_summary(meeting_id, newer.id),
        Err(StoreError::NothingToRestore)
    ));
    assert_eq!(store.latest_summary(meeting_id).unwrap(), Some(newer));
}

#[test]
fn refuses_to_restore_over_a_summary_you_did_not_see() {
    let Edited {
        store,
        meeting_id,
        original,
    } = with_summary("Ava ships");
    let edited = store
        .edit_summary(meeting_id, original.id, "Ben ships")
        .unwrap();
    let newer = store
        .insert_summary(summary(meeting_id, "Cara ships", true))
        .unwrap();

    assert!(matches!(
        store.restore_previous_summary(meeting_id, edited.id),
        Err(StoreError::SummaryReplaced)
    ));
    assert_eq!(store.latest_summary(meeting_id).unwrap(), Some(newer));
}

#[test]
fn never_restores_another_meeting_s_summary() {
    let Edited {
        store, original, ..
    } = with_summary("Ava ships");
    store
        .edit_summary(original.meeting_id, original.id, "Ben ships")
        .unwrap();
    let other = store.create_meeting("Other").unwrap().id;

    let first = store
        .insert_summary(summary(other, "Other notes", true))
        .unwrap();

    assert!(!first.can_restore);
    assert!(matches!(
        store.restore_previous_summary(other, first.id),
        Err(StoreError::NothingToRestore)
    ));
}

fn say(store: &Store, meeting_id: i64, start_ms: i64, end_ms: i64) {
    store
        .insert_segment(NewSegment {
            meeting_id,
            source: Source::Them,
            start_ms,
            end_ms,
            text: "One more thing.".into(),
            language: None,
            speaker: None,
        })
        .unwrap();
}

fn exported_as_final(store: &Store) -> bool {
    store.export_meetings(None).unwrap()[0]
        .summary
        .as_ref()
        .unwrap()
        .is_final
}

#[test]
fn a_summary_is_partial_once_the_transcript_goes_past_it() {
    let Edited {
        store,
        meeting_id,
        original,
    } = with_summary("Ava ships");
    store
        .edit_summary(meeting_id, original.id, "Ben ships")
        .unwrap();
    assert!(exported_as_final(&store));

    say(&store, meeting_id, 59_000, 60_001);

    let latest = store.latest_summary(meeting_id).unwrap().unwrap();
    assert_eq!(latest.body_markdown, "Ben ships");
    assert!(!latest.is_final);
    assert!(!exported_as_final(&store));
}

#[test]
fn a_summary_that_covers_every_line_stays_whole() {
    let Edited {
        store, meeting_id, ..
    } = with_summary("Ava ships");
    let other = store.create_meeting("Other").unwrap().id;

    say(&store, meeting_id, 58_000, 60_000);
    say(&store, other, 90_000, 95_000);

    assert!(store.latest_summary(meeting_id).unwrap().unwrap().is_final);
}

#[test]
fn a_new_summary_covers_the_lines_that_the_edit_did_not() {
    let Edited {
        store,
        meeting_id,
        original,
    } = with_summary("Ava ships");
    say(&store, meeting_id, 70_000, 75_000);
    let edited = store
        .edit_summary(meeting_id, original.id, "Ben ships")
        .unwrap();
    assert!(!edited.is_final);

    let newer = store
        .insert_summary(NewSummary {
            upto_ms: 75_000,
            ..summary(meeting_id, "All of it", true)
        })
        .unwrap();

    assert!(newer.is_final);
    assert!(!restore(&store, &newer).is_final);
}

#[test]
fn a_new_summary_is_the_newest_after_the_clock_goes_back() {
    let Edited {
        store, meeting_id, ..
    } = with_summary("Ava ships");
    store
        .conn()
        .execute("UPDATE summaries SET created_at = created_at + 3600000", [])
        .unwrap();

    let newer = store
        .insert_summary(summary(meeting_id, "Cara ships", true))
        .unwrap();

    assert_eq!(store.latest_summary(meeting_id).unwrap(), Some(newer));
}
