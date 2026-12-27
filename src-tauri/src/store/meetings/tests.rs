use super::*;
use crate::store::{NewExchange, NewSummary};
use crate::vault::key::DatabaseKey;

fn store() -> Store {
    Store::open_in_memory().unwrap()
}

#[test]
fn creates_a_meeting_with_empty_notes() {
    let store = store();

    let meeting = store.create_meeting("Design sync").unwrap();
    let detail = store.get_meeting(meeting.id).unwrap();

    assert_eq!(detail.meeting, meeting);
    assert_eq!(detail.meeting.title, "Design sync");
    assert_eq!(detail.notes_markdown, "");
    assert_eq!(detail.meeting.started_at, None);
}

#[test]
fn normalizes_titles() {
    assert_eq!(normalize_title("  Standup  "), "Standup");
    assert_eq!(normalize_title("   "), DEFAULT_TITLE);
    assert_eq!(
        normalize_title(&"x".repeat(500)).chars().count(),
        MAX_TITLE_CHARS
    );
}

#[test]
fn names_an_untitled_meeting_as_the_window_does() {
    let window: serde_json::Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/shared/default-title.json"
    ))
    .unwrap();

    assert_eq!(window["title"], DEFAULT_TITLE);
}

#[test]
fn lists_meetings_newest_first() {
    let store = store();
    let first = store.create_meeting("First").unwrap();
    let second = store.create_meeting("Second").unwrap();

    let page = store.list_meetings(None, 50).unwrap();

    assert_eq!(ids(&page.meetings), vec![second.id, first.id]);
    assert_eq!(page.next, None);
}

#[test]
fn lists_nothing_for_a_new_database() {
    let page = store().list_meetings(None, 50).unwrap();

    assert!(page.meetings.is_empty());
    assert_eq!(page.next, None);
}

fn ids(meetings: &[Meeting]) -> Vec<i64> {
    meetings.iter().map(|m| m.id).collect()
}

fn meetings_created_at(store: &Store, times: &[i64]) -> Vec<Meeting> {
    times
        .iter()
        .map(|&at| {
            let meeting = store.create_meeting("Meeting").unwrap();
            store
                .conn()
                .execute(
                    "UPDATE meetings SET created_at = ?1 WHERE id = ?2",
                    params![at, meeting.id],
                )
                .unwrap();
            Meeting {
                created_at: at,
                ..meeting
            }
        })
        .collect()
}

fn all_pages(store: &Store, limit: u32) -> Vec<MeetingPage> {
    let mut pages = vec![store.list_meetings(None, limit).unwrap()];
    while let Some(next) = pages.last().unwrap().next {
        pages.push(store.list_meetings(Some(next), limit).unwrap());
    }
    pages
}

#[test]
fn pages_through_every_meeting_once_in_order() {
    let store = store();
    let made = meetings_created_at(&store, &[100, 200, 200, 200, 300, 400, 400]);
    let mut expected = made.clone();
    expected.sort_by_key(|m| std::cmp::Reverse((m.created_at, m.id)));

    let pages = all_pages(&store, 3);

    let sizes: Vec<usize> = pages.iter().map(|p| p.meetings.len()).collect();
    assert_eq!(sizes, vec![3, 3, 1]);
    let listed: Vec<Meeting> = pages.into_iter().flat_map(|p| p.meetings).collect();
    assert_eq!(listed, expected);
}

#[test]
fn ends_without_an_empty_page_when_the_last_page_is_full() {
    let store = store();
    meetings_created_at(&store, &[1, 2, 3, 4]);

    let pages = all_pages(&store, 2);

    assert_eq!(pages.len(), 2);
    assert_eq!(pages[1].meetings.len(), 2);
    assert_eq!(pages[1].next, None);
}

#[test]
fn keeps_its_place_when_meetings_change_between_pages() {
    let store = store();
    let made = meetings_created_at(&store, &[1, 2, 3, 4, 5]);
    let first = store.list_meetings(None, 2).unwrap();
    assert_eq!(ids(&first.meetings), vec![made[4].id, made[3].id]);

    store.create_meeting("Newer").unwrap();
    store.delete_meeting(made[3].id).unwrap();
    let second = store.list_meetings(first.next, 2).unwrap();

    assert_eq!(ids(&second.meetings), vec![made[2].id, made[1].id]);
}

#[test]
fn clamps_the_page_size() {
    let store = store();
    meetings_created_at(&store, &vec![7; MAX_PAGE_SIZE as usize + 1]);

    assert_eq!(store.list_meetings(None, 0).unwrap().meetings.len(), 1);
    let largest = store.list_meetings(None, u32::MAX).unwrap();
    assert_eq!(largest.meetings.len(), MAX_PAGE_SIZE as usize);
    assert!(largest.next.is_some());
}

#[test]
fn seeks_pages_through_the_creation_index() {
    let store = store();
    let conn = store.conn();
    let cursor = MeetingCursor {
        sorted_by: 1,
        id: 1,
    };
    let (sql, params) = page_query(&MeetingFilter::default(), cursor, 1);
    let plan: Vec<String> = conn
        .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
        .unwrap()
        .query_map(params_from_iter(params), |row| row.get(3))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    let plan = plan.join("; ");

    assert!(plan.contains("INDEX meetings_page"), "{plan}");
    assert!(!plan.contains("TEMP B-TREE"), "{plan}");
}

#[test]
fn renames_a_meeting() {
    let store = store();
    let meeting = store.create_meeting("Old").unwrap();

    let stored = store.rename_meeting(meeting.id, "  New  ").unwrap();

    assert_eq!(stored, "New");
    assert_eq!(store.get_meeting(meeting.id).unwrap().meeting.title, "New");
}

#[test]
fn names_an_untitled_meeting() {
    let store = store();
    let meeting = store.create_meeting("").unwrap();

    let stored = store
        .name_untitled_meeting(meeting.id, "  Budget review  ")
        .unwrap();

    assert_eq!(stored.as_deref(), Some("Budget review"));
    assert_eq!(
        store.get_meeting(meeting.id).unwrap().meeting.title,
        "Budget review"
    );
}

#[test]
fn keeps_a_title_of_its_own() {
    let store = store();
    let meeting = store.create_meeting("").unwrap();
    store.rename_meeting(meeting.id, "Mine").unwrap();

    let stored = store
        .name_untitled_meeting(meeting.id, "Generated")
        .unwrap();

    assert_eq!(stored, None);
    assert_eq!(store.get_meeting(meeting.id).unwrap().meeting.title, "Mine");
}

#[test]
fn keeps_the_default_for_an_empty_name() {
    let store = store();
    let meeting = store.create_meeting("").unwrap();

    assert_eq!(
        store.name_untitled_meeting(meeting.id, "   ").unwrap(),
        None
    );
    assert_eq!(
        store.get_meeting(meeting.id).unwrap().meeting.title,
        DEFAULT_TITLE
    );
}

#[test]
fn updates_notes() {
    let store = store();
    let meeting = store.create_meeting("Notes").unwrap();

    let updated_at = store.update_notes(meeting.id, "- ship it").unwrap();
    let detail = store.get_meeting(meeting.id).unwrap();

    assert_eq!(detail.notes_markdown, "- ship it");
    assert_eq!(detail.notes_updated_at, updated_at);
}

#[test]
fn deletes_a_meeting_and_its_notes() {
    let store = store();
    let meeting = store.create_meeting("Gone").unwrap();

    store.delete_meeting(meeting.id).unwrap();

    assert!(matches!(
        store.get_meeting(meeting.id),
        Err(StoreError::MeetingNotFound(_))
    ));
    let orphaned: i64 = store
        .conn()
        .query_row("SELECT COUNT(*) FROM notes", [], |row| row.get(0))
        .unwrap();
    assert_eq!(orphaned, 0);
}

#[test]
fn reports_missing_meetings() {
    let store = store();

    assert!(matches!(
        store.get_meeting(42),
        Err(StoreError::MeetingNotFound(42))
    ));
    assert!(matches!(
        store.rename_meeting(42, "x"),
        Err(StoreError::MeetingNotFound(42))
    ));
    assert!(matches!(
        store.update_notes(42, "x"),
        Err(StoreError::MeetingNotFound(42))
    ));
    assert!(matches!(
        store.delete_meeting(42),
        Err(StoreError::MeetingNotFound(42))
    ));
}

#[test]
fn persists_across_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("notes.db");
    let id = {
        let store = Store::open(&path, &DatabaseKey::from_bytes([1; 32])).unwrap();
        let meeting = store.create_meeting("Kept").unwrap();
        store.update_notes(meeting.id, "remember this").unwrap();
        meeting.id
    };

    let reopened = Store::open(&path, &DatabaseKey::from_bytes([1; 32])).unwrap();

    assert_eq!(
        reopened.get_meeting(id).unwrap().notes_markdown,
        "remember this"
    );
}

#[test]
fn numbers_new_meetings_in_order() {
    let store = store();

    let first = store.create_meeting("First").unwrap();
    let second = store.create_meeting("Second").unwrap();

    assert_eq!((first.id, second.id), (1, 2));
}

#[test]
fn never_gives_a_new_meeting_the_id_of_a_deleted_one() {
    let store = store();
    let first = store.create_meeting("First").unwrap();
    let newest = store.create_meeting("Newest").unwrap();

    store.delete_meeting(newest.id).unwrap();
    let after_newest = store.create_meeting("After the newest").unwrap();
    assert!(after_newest.id > newest.id);

    store.delete_meeting(first.id).unwrap();
    store.delete_meeting(after_newest.id).unwrap();
    let after_all = store.create_meeting("After all").unwrap();
    assert!(after_all.id > after_newest.id);
}

#[test]
fn remembers_deleted_ids_after_the_database_reopens() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("earshot.db");
    let store = Store::open(&path, &DatabaseKey::from_bytes([1; 32])).unwrap();
    let deleted = store.create_meeting("Gone").unwrap();
    store.delete_meeting(deleted.id).unwrap();
    drop(store);

    let reopened = Store::open(&path, &DatabaseKey::from_bytes([1; 32])).unwrap();
    let created = reopened.create_meeting("New").unwrap();

    assert!(created.id > deleted.id);
}

#[test]
fn late_results_of_a_deleted_meeting_stay_out_of_a_new_meeting() {
    let store = store();
    let deleted = store.create_meeting("").unwrap();
    store.delete_meeting(deleted.id).unwrap();
    let created = store.create_meeting("").unwrap();

    let saved = store.insert_summary(NewSummary {
        meeting_id: deleted.id,
        upto_ms: 0,
        is_final: true,
        body_markdown: "Old summary".into(),
        model_id: "test-model".into(),
    });
    let answered = store.insert_chat_exchange(NewExchange {
        meeting_id: deleted.id,
        question: "Old question".into(),
        answer_markdown: "Old answer".into(),
        sources: Vec::new(),
        model_id: "test-model".into(),
    });
    let named = store
        .name_untitled_meeting(deleted.id, "Old title")
        .unwrap();

    assert!(matches!(saved, Err(StoreError::MeetingNotFound(id)) if id == deleted.id));
    assert!(matches!(answered, Err(StoreError::MeetingNotFound(id)) if id == deleted.id));
    assert_eq!(named, None);
    assert!(store.chat_messages(created.id).unwrap().is_empty());
    assert_eq!(store.latest_summary(created.id).unwrap(), None);
    let title = store.get_meeting(created.id).unwrap().meeting.title;
    assert_eq!(title, DEFAULT_TITLE);
}

#[test]
fn the_window_gets_and_sends_the_cursor_as_created_at() {
    let cursor = MeetingCursor {
        sorted_by: 1,
        id: 2,
    };
    let sent = serde_json::json!({ "createdAt": 1, "id": 2 });

    assert_eq!(serde_json::to_value(cursor).unwrap(), sent);
    assert_eq!(
        serde_json::from_value::<MeetingCursor>(sent).unwrap(),
        cursor
    );
}
