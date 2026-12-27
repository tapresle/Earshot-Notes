use super::*;
use std::collections::BTreeMap;

#[test]
fn labels_speakers_the_way_the_window_does() {
    let window: BTreeMap<String, String> = serde_json::from_str(include_str!(
        "../../../tests/fixtures/shared/speaker-labels.json"
    ))
    .unwrap();
    let core: BTreeMap<String, String> = [Source::Me, Source::Them]
        .into_iter()
        .map(|source| {
            let name = serde_json::to_value(source).unwrap();
            (name.as_str().unwrap().to_owned(), source.label().to_owned())
        })
        .collect();

    assert_eq!(core, window);
}

fn segment(meeting_id: i64, source: Source, start_ms: i64, text: &str) -> NewSegment {
    NewSegment {
        meeting_id,
        source,
        start_ms,
        end_ms: start_ms + 1000,
        text: text.to_owned(),
        language: Some("en".to_owned()),
        speaker: None,
    }
}

#[test]
fn first_recording_starts_the_meeting_timeline() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();

    let offset = store.recording_offset(meeting.id).unwrap();
    store.begin_recording(meeting.id).unwrap();

    assert_eq!(offset, 0);
    let detail = store.get_meeting(meeting.id).unwrap();
    assert!(detail.meeting.started_at.is_some());
    assert_eq!(detail.meeting.ended_at, None);
}

#[test]
fn resuming_continues_the_timeline_and_reopens_the_meeting() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    store.begin_recording(meeting.id).unwrap();
    store.end_recording(meeting.id).unwrap();
    store
        .conn()
        .execute(
            "UPDATE meetings SET started_at = started_at - 60000 WHERE id = ?1",
            [meeting.id],
        )
        .unwrap();

    let offset = store.recording_offset(meeting.id).unwrap();
    store.begin_recording(meeting.id).unwrap();

    assert!((60_000..61_000).contains(&offset), "{offset}");
    assert_eq!(
        store.get_meeting(meeting.id).unwrap().meeting.ended_at,
        None
    );
}

const STARTED_LONG_AGO: i64 = 1_700_000_000_000;

fn interrupted_meeting(store: &Store, title: &str) -> i64 {
    let meeting = store.create_meeting(title).unwrap();
    store
        .conn()
        .execute(
            "UPDATE meetings SET started_at = ?1 WHERE id = ?2",
            params![STARTED_LONG_AGO, meeting.id],
        )
        .unwrap();
    meeting.id
}

fn ended_at(store: &Store, meeting_id: i64) -> Option<i64> {
    store.get_meeting(meeting_id).unwrap().meeting.ended_at
}

#[test]
fn an_interrupted_recording_ends_with_the_line_that_ends_last() {
    let store = Store::open_in_memory().unwrap();
    let meeting = interrupted_meeting(&store, "Sync");
    let long_line = NewSegment {
        end_ms: 28_000,
        ..segment(meeting, Source::Them, 1000, "a long answer")
    };
    store.insert_segment(long_line).unwrap();
    store
        .insert_segment(segment(meeting, Source::Me, 5000, "a short reply"))
        .unwrap();
    store.insert_mark(meeting, 20_000).unwrap();

    assert_eq!(store.close_interrupted_recordings().unwrap(), 1);

    assert_eq!(ended_at(&store, meeting), Some(STARTED_LONG_AGO + 28_000));
}

#[test]
fn an_interrupted_recording_ends_at_a_mark_after_its_last_line() {
    let store = Store::open_in_memory().unwrap();
    let meeting = interrupted_meeting(&store, "Sync");
    store
        .insert_segment(segment(meeting, Source::Me, 5000, "the last line"))
        .unwrap();
    store.insert_mark(meeting, 9000).unwrap();

    store.close_interrupted_recordings().unwrap();

    assert_eq!(ended_at(&store, meeting), Some(STARTED_LONG_AGO + 9000));
}

#[test]
fn an_interrupted_recording_without_lines_or_marks_ends_when_it_started() {
    let store = Store::open_in_memory().unwrap();
    let empty = interrupted_meeting(&store, "Empty");
    let other = interrupted_meeting(&store, "Other");
    store
        .insert_segment(segment(other, Source::Me, 5000, "in another meeting"))
        .unwrap();

    assert_eq!(store.close_interrupted_recordings().unwrap(), 2);

    assert_eq!(ended_at(&store, empty), Some(STARTED_LONG_AGO));
}

#[test]
fn closing_interrupted_recordings_leaves_other_meetings_alone() {
    let store = Store::open_in_memory().unwrap();
    let never = store.create_meeting("Never recorded").unwrap();
    let ended = store.create_meeting("Ended").unwrap();
    store.begin_recording(ended.id).unwrap();
    store.end_recording(ended.id).unwrap();
    store
        .insert_segment(segment(ended.id, Source::Me, 5000, "a line"))
        .unwrap();
    let saved_end = ended_at(&store, ended.id);

    assert_eq!(store.close_interrupted_recordings().unwrap(), 0);

    assert_eq!(ended_at(&store, ended.id), saved_end);
    let never = store.get_meeting(never.id).unwrap().meeting;
    assert_eq!((never.started_at, never.ended_at), (None, None));
}

#[test]
fn stores_and_lists_segments_in_timeline_order() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    let other = store.create_meeting("Other").unwrap();
    store
        .insert_segment(segment(meeting.id, Source::Them, 5000, "second"))
        .unwrap();
    store
        .insert_segment(segment(meeting.id, Source::Me, 1000, "first"))
        .unwrap();
    store
        .insert_segment(segment(other.id, Source::Me, 0, "elsewhere"))
        .unwrap();

    let segments = store.list_segments(meeting.id).unwrap();

    let texts: Vec<(&str, Source)> = segments
        .iter()
        .map(|s| (s.text.as_str(), s.source))
        .collect();
    assert_eq!(texts, vec![("first", Source::Me), ("second", Source::Them)]);
}

#[test]
fn keeps_the_speaker_name_of_a_segment() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    let named = NewSegment {
        speaker: Some("Ava Stone".into()),
        ..segment(meeting.id, Source::Them, 5000, "Ship it.")
    };

    let saved = store.insert_segment(named).unwrap();

    assert_eq!(saved.speaker.as_deref(), Some("Ava Stone"));
    assert_eq!(
        store.list_segments(meeting.id).unwrap()[0]
            .speaker
            .as_deref(),
        Some("Ava Stone")
    );
}

#[test]
fn labels_a_participant_line_with_its_speaker_when_known() {
    let line = |source, speaker: Option<&str>| TranscriptSegment {
        id: 1,
        meeting_id: 1,
        source,
        start_ms: 0,
        end_ms: 1000,
        text: "Ship it.".into(),
        language: None,
        speaker: speaker.map(str::to_owned),
        edited: false,
    };

    assert_eq!(
        line(Source::Them, Some("Ava Stone")).speaker_label(),
        "Ava Stone"
    );
    assert_eq!(
        line(Source::Them, None).speaker_label(),
        "Meeting Participants"
    );
    assert_eq!(
        line(Source::Them, Some(" ")).speaker_label(),
        "Meeting Participants"
    );
    assert_eq!(line(Source::Me, Some("Ava Stone")).speaker_label(), "Me");
}

#[test]
fn rejects_segments_for_a_missing_meeting() {
    let store = Store::open_in_memory().unwrap();

    assert!(matches!(
        store.insert_segment(segment(99, Source::Me, 0, "orphan")),
        Err(StoreError::MeetingNotFound(99))
    ));
}

#[test]
fn deleting_a_meeting_deletes_its_transcript() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    store
        .insert_segment(segment(meeting.id, Source::Me, 0, "gone soon"))
        .unwrap();

    store.delete_meeting(meeting.id).unwrap();

    assert!(store.list_segments(meeting.id).unwrap().is_empty());
}

#[test]
fn reports_missing_meetings_for_recording() {
    let store = Store::open_in_memory().unwrap();

    assert!(matches!(
        store.recording_offset(5),
        Err(StoreError::MeetingNotFound(5))
    ));
    assert!(matches!(
        store.begin_recording(5),
        Err(StoreError::MeetingNotFound(5))
    ));
    assert!(matches!(
        store.end_recording(5),
        Err(StoreError::MeetingNotFound(5))
    ));
}
