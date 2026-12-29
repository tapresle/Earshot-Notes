use super::*;
use crate::store::{NewSegment, Source};

fn segment(
    store: &Store,
    meeting_id: i64,
    source: Source,
    start_ms: i64,
    speaker: Option<&str>,
) -> i64 {
    store
        .insert_segment(NewSegment {
            meeting_id,
            source,
            start_ms,
            end_ms: start_ms + 1_000,
            text: "Hello there.".into(),
            language: None,
            speaker: speaker.map(str::to_owned),
        })
        .unwrap()
        .id
}

fn label(segment_id: i64, group: i64, label: &str) -> VoiceLabel {
    VoiceLabel {
        segment_id,
        group,
        label: label.into(),
    }
}

fn speakers(store: &Store, meeting_id: i64) -> Vec<Option<String>> {
    store
        .list_segments(meeting_id)
        .unwrap()
        .into_iter()
        .map(|s| s.speaker)
        .collect()
}

#[test]
fn keeps_each_embedding_exactly() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    let id = segment(&store, meeting.id, Source::Them, 0, None);
    store.save_voice_embedding(id, &[0.25, -1.5, 3.0]).unwrap();
    let lines = store.voice_lines(meeting.id).unwrap();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].embedding, vec![0.25, -1.5, 3.0]);
}

#[test]
fn lists_only_participant_lines_with_embeddings_in_time_order() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    let later = segment(&store, meeting.id, Source::Them, 5_000, None);
    let earlier = segment(&store, meeting.id, Source::Them, 1_000, Some("Ava Stone"));
    let mine = segment(&store, meeting.id, Source::Me, 0, None);
    segment(&store, meeting.id, Source::Them, 9_000, None);
    for id in [later, earlier, mine] {
        store.save_voice_embedding(id, &[1.0]).unwrap();
    }
    let ids: Vec<i64> = store
        .voice_lines(meeting.id)
        .unwrap()
        .iter()
        .map(|l| l.segment_id)
        .collect();
    assert_eq!(ids, vec![earlier, later]);
}

#[test]
fn never_relabels_a_line_a_call_app_named() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    let named = segment(&store, meeting.id, Source::Them, 0, Some("Ava Stone"));
    let unnamed = segment(&store, meeting.id, Source::Them, 2_000, None);
    let changed = store
        .apply_voice_labels(
            meeting.id,
            &[label(named, 0, "Speaker 1"), label(unnamed, 0, "Ava Stone")],
        )
        .unwrap();
    assert_eq!(changed, vec![unnamed]);
    assert_eq!(
        speakers(&store, meeting.id),
        vec![Some("Ava Stone".into()), Some("Ava Stone".into())]
    );
}

#[test]
fn relabels_its_own_lines_and_reports_only_changes() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    let line = segment(&store, meeting.id, Source::Them, 0, None);
    let first = store.apply_voice_labels(meeting.id, &[label(line, 0, "Speaker 1")]);
    assert_eq!(first.unwrap(), vec![line]);
    let same = store.apply_voice_labels(meeting.id, &[label(line, 0, "Speaker 1")]);
    assert!(same.unwrap().is_empty());
    let moved = store.apply_voice_labels(meeting.id, &[label(line, 1, "Speaker 2")]);
    assert_eq!(moved.unwrap(), vec![line]);
    assert_eq!(speakers(&store, meeting.id), vec![Some("Speaker 2".into())]);
}

#[test]
fn never_labels_a_line_of_another_meeting_or_the_note_taker() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    let other = store.create_meeting("Other").unwrap();
    let elsewhere = segment(&store, other.id, Source::Them, 0, None);
    let mine = segment(&store, meeting.id, Source::Me, 0, None);
    let changed = store
        .apply_voice_labels(
            meeting.id,
            &[
                label(elsewhere, 0, "Speaker 1"),
                label(mine, 0, "Speaker 1"),
            ],
        )
        .unwrap();
    assert!(changed.is_empty());
}

#[test]
fn counts_only_names_from_a_call_app() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    let line = segment(&store, meeting.id, Source::Them, 0, None);
    assert!(!store.has_call_names(meeting.id).unwrap());
    store
        .apply_voice_labels(meeting.id, &[label(line, 0, "Speaker 1")])
        .unwrap();
    assert!(!store.has_call_names(meeting.id).unwrap());
    segment(&store, meeting.id, Source::Them, 2_000, Some("Ava Stone"));
    assert!(store.has_call_names(meeting.id).unwrap());
}

#[test]
fn deletes_embeddings_of_finished_meetings_that_started_before_the_cutoff() {
    let store = Store::open_in_memory().unwrap();
    let old = store.create_meeting("Old").unwrap();
    let recording = store.create_meeting("Still recording").unwrap();
    let recent = store.create_meeting("Recent").unwrap();
    let mut ids = Vec::new();
    for meeting in [&old, &recording, &recent] {
        store.begin_recording(meeting.id).unwrap();
        let id = segment(&store, meeting.id, Source::Them, 0, None);
        store.save_voice_embedding(id, &[1.0]).unwrap();
        ids.push(id);
    }
    store.end_recording(old.id).unwrap();
    store.end_recording(recent.id).unwrap();
    store
        .conn()
        .execute(
            "UPDATE meetings SET started_at = 1000 WHERE id IN (?1, ?2)",
            params![old.id, recording.id],
        )
        .unwrap();
    assert_eq!(
        store
            .delete_voice_embeddings_of_meetings(2_000, i64::MAX)
            .unwrap(),
        1
    );
    assert!(store.voice_lines(old.id).unwrap().is_empty());
    assert_eq!(store.voice_lines(recording.id).unwrap().len(), 1);
    assert_eq!(store.voice_lines(recent.id).unwrap().len(), 1);
}

#[test]
fn keeps_embeddings_of_an_old_meeting_that_ended_after_the_limit() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    let id = segment(&store, meeting.id, Source::Them, 0, None);
    store.save_voice_embedding(id, &[1.0]).unwrap();
    store.set_meeting_times(meeting.id, 1_000, 5_000);
    assert_eq!(
        store
            .delete_voice_embeddings_of_meetings(2_000, 4_999)
            .unwrap(),
        0
    );
    assert_eq!(
        store
            .delete_voice_embeddings_of_meetings(2_000, 5_000)
            .unwrap(),
        1
    );
}

#[test]
fn lists_the_names_of_participant_lines_without_an_embedding() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    let other = store.create_meeting("Retro").unwrap();
    segment(&store, meeting.id, Source::Them, 0, Some("Speaker 1"));
    segment(&store, meeting.id, Source::Them, 1_000, Some("Speaker 1"));
    segment(&store, meeting.id, Source::Them, 2_000, None);
    segment(&store, meeting.id, Source::Me, 3_000, Some("Speaker 2"));
    segment(&store, other.id, Source::Them, 0, Some("Speaker 3"));
    let kept = segment(&store, meeting.id, Source::Them, 4_000, Some("Speaker 4"));
    store.save_voice_embedding(kept, &[1.0]).unwrap();
    assert_eq!(
        store.names_without_voice_embeddings(meeting.id).unwrap(),
        HashSet::from(["Speaker 1".to_owned()])
    );
}

#[test]
fn deleting_a_meeting_deletes_its_embeddings() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    let id = segment(&store, meeting.id, Source::Them, 0, None);
    store.save_voice_embedding(id, &[1.0]).unwrap();
    store.delete_meeting(meeting.id).unwrap();
    let rows: i64 = store
        .conn()
        .query_row("SELECT COUNT(*) FROM voice_embeddings", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(rows, 0);
}

#[test]
fn deletes_every_embedding() {
    let store = Store::open_in_memory().unwrap();
    for title in ["One", "Two"] {
        let meeting = store.create_meeting(title).unwrap();
        let id = segment(&store, meeting.id, Source::Them, 0, None);
        store.save_voice_embedding(id, &[1.0]).unwrap();
    }
    assert_eq!(store.delete_all_voice_embeddings().unwrap(), 2);
}

#[test]
fn stores_and_clears_the_grouping_error() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    store
        .set_voice_groups_error(meeting.id, Some("the voice model isn't downloaded"))
        .unwrap();
    assert_eq!(
        store
            .get_meeting(meeting.id)
            .unwrap()
            .voice_groups_error
            .as_deref(),
        Some("the voice model isn't downloaded")
    );
    store.set_voice_groups_error(meeting.id, None).unwrap();
    assert_eq!(
        store.get_meeting(meeting.id).unwrap().voice_groups_error,
        None
    );
    assert!(matches!(
        store.set_voice_groups_error(9_999, None),
        Err(StoreError::MeetingNotFound(9_999))
    ));
}

#[test]
fn renames_every_participant_line_with_the_name_in_one_meeting() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    let other = store.create_meeting("Retro").unwrap();
    let grouped = segment(&store, meeting.id, Source::Them, 0, None);
    let named = segment(&store, meeting.id, Source::Them, 1_000, Some("Speaker 2"));
    let mine = segment(&store, meeting.id, Source::Me, 2_000, Some("Speaker 2"));
    let elsewhere = segment(&store, other.id, Source::Them, 0, Some("Speaker 2"));
    let kept = segment(&store, meeting.id, Source::Them, 3_000, Some("Speaker 1"));
    store
        .apply_voice_labels(meeting.id, &[label(grouped, 1, "Speaker 2")])
        .unwrap();

    let mut renamed = store
        .rename_speaker(meeting.id, "Speaker 2", "Cy Park")
        .unwrap();
    renamed.sort();

    assert_eq!(renamed, vec![grouped, named]);
    let speakers: Vec<(i64, Option<String>)> = store
        .list_segments(meeting.id)
        .unwrap()
        .into_iter()
        .map(|s| (s.id, s.speaker))
        .collect();
    assert_eq!(
        speakers,
        vec![
            (grouped, Some("Cy Park".into())),
            (named, Some("Cy Park".into())),
            (mine, Some("Speaker 2".into())),
            (kept, Some("Speaker 1".into()))
        ]
    );
    assert_eq!(
        store.list_segments(other.id).unwrap()[0].speaker.as_deref(),
        Some("Speaker 2")
    );
    assert_eq!(elsewhere, store.list_segments(other.id).unwrap()[0].id);
}

#[test]
fn a_renamed_line_is_never_relabeled_by_the_job() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    let line = segment(&store, meeting.id, Source::Them, 0, None);
    store
        .apply_voice_labels(meeting.id, &[label(line, 0, "Speaker 1")])
        .unwrap();
    store
        .rename_speaker(meeting.id, "Speaker 1", "Cy Park")
        .unwrap();

    let changed = store
        .apply_voice_labels(meeting.id, &[label(line, 3, "Speaker 4")])
        .unwrap();

    assert!(changed.is_empty());
    assert_eq!(
        store.list_segments(meeting.id).unwrap()[0]
            .speaker
            .as_deref(),
        Some("Cy Park")
    );
}
