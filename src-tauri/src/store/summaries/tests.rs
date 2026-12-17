use super::*;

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
