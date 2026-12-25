use super::*;
use crate::marks::is_marked;
use crate::store::{NewSegment, Source};

fn store() -> Store {
    let store = Store::open_in_memory().unwrap();
    store.create_meeting("Sync").unwrap();
    store
}

fn line(store: &Store, source: Source, start_ms: i64, text: &str) -> i64 {
    store
        .insert_transcribed_segment(NewSegment {
            meeting_id: 1,
            source,
            start_ms,
            end_ms: start_ms + 4_000,
            text: text.into(),
            language: None,
            speaker: None,
        })
        .unwrap()
        .segment
        .unwrap()
        .id
}

fn marked(store: &Store) -> Vec<String> {
    let marks = store.list_marks(1).unwrap();
    store
        .list_segments(1)
        .unwrap()
        .into_iter()
        .filter(|segment| is_marked(&marks, segment))
        .map(|segment| segment.text)
        .collect()
}

#[test]
fn a_line_saved_after_the_click_gets_its_mark() {
    let store = store();

    store.insert_mark(1, 62_000).unwrap();
    line(&store, Source::Them, 60_000, "The deadline moved to May.");

    assert_eq!(marked(&store), ["The deadline moved to May."]);
}

#[test]
fn a_line_that_starts_after_the_click_gets_no_mark() {
    let store = store();

    store.insert_mark(1, 62_000).unwrap();
    line(&store, Source::Them, 62_500, "Next topic.");

    assert_eq!(marked(&store), [""; 0]);
    assert_eq!(store.list_marks(1).unwrap().len(), 1);
}

#[test]
fn an_edited_line_keeps_its_mark() {
    let store = store();
    let id = line(&store, Source::Them, 60_000, "The dead line moved.");
    store.insert_mark(1, 62_000).unwrap();

    store.edit_segment(id, "The deadline moved.").unwrap();

    assert_eq!(marked(&store), ["The deadline moved."]);
}

#[test]
fn lists_the_marks_of_one_meeting_in_time_order() {
    let store = store();
    store.create_meeting("Retro").unwrap();
    store.insert_mark(1, 90_000).unwrap();
    store.insert_mark(2, 50_000).unwrap();
    store.insert_mark(1, 40_000).unwrap();

    let times: Vec<i64> = store
        .list_marks(1)
        .unwrap()
        .iter()
        .map(|m| m.to_ms)
        .collect();

    assert_eq!(times, [40_000, 90_000]);
}

#[test]
fn refuses_a_mark_on_a_missing_meeting() {
    let result = store().insert_mark(99, 1_000);

    assert!(matches!(result, Err(StoreError::MeetingNotFound(99))));
}

#[test]
fn deleting_a_meeting_deletes_its_marks_and_no_others() {
    let store = store();
    store.create_meeting("Retro").unwrap();
    store.insert_mark(1, 10_000).unwrap();
    store.insert_mark(2, 10_000).unwrap();

    store.delete_meeting(1).unwrap();

    assert!(store.list_marks(1).unwrap().is_empty());
    assert_eq!(store.list_marks(2).unwrap().len(), 1);
}

#[test]
fn removes_every_mark_on_a_line_and_keeps_the_others() {
    let store = store();
    let id = line(&store, Source::Them, 60_000, "The deadline moved.");
    line(&store, Source::Them, 200_000, "The budget is approved.");
    store.insert_mark(1, 62_000).unwrap();
    store.insert_mark(1, 70_000).unwrap();
    store.insert_mark(1, 201_000).unwrap();

    let meeting_id = store.remove_marks_on(id).unwrap();

    assert_eq!(meeting_id, 1);
    assert_eq!(marked(&store), ["The budget is approved."]);
}

#[test]
fn refuses_to_remove_marks_from_a_missing_line() {
    let store = store();
    store.insert_mark(1, 62_000).unwrap();

    let result = store.remove_marks_on(99);

    assert!(matches!(result, Err(StoreError::SegmentNotFound(99))));
    assert_eq!(store.list_marks(1).unwrap().len(), 1);
}

#[test]
fn removes_one_mark_and_keeps_another_on_the_same_line() {
    let store = store();
    line(&store, Source::Them, 60_000, "The deadline moved.");
    store.insert_mark(1, 62_000).unwrap();
    store.insert_mark(1, 70_000).unwrap();
    let first = store.list_marks(1).unwrap()[0];

    let meeting_id = store.remove_mark(first.id).unwrap();

    assert_eq!(meeting_id, Some(1));
    let left = store.list_marks(1).unwrap();
    assert_eq!(left.iter().map(|m| m.to_ms).collect::<Vec<_>>(), [70_000]);
    assert_eq!(marked(&store), ["The deadline moved."]);
}

#[test]
fn removing_a_missing_mark_removes_nothing() {
    let store = store();
    store.insert_mark(1, 62_000).unwrap();

    let meeting_id = store.remove_mark(99).unwrap();

    assert_eq!(meeting_id, None);
    assert_eq!(store.list_marks(1).unwrap().len(), 1);
}
