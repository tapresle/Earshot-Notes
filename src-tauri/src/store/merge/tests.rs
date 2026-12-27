use std::path::PathBuf;

use super::*;
use crate::store::{Citation, NewSegment, Source};
use crate::vault::testing::{SECRET, encrypted_database, key};

struct Two {
    dir: tempfile::TempDir,
    current: Store,
}

impl Two {
    fn old(&self) -> PathBuf {
        self.dir.path().join("old.db")
    }

    fn merge(&self) -> Result<Merged, StoreError> {
        self.current
            .merge(&self.old(), &key(1), "earshot-locked-2026-12-26")
    }
}

fn two_databases() -> Two {
    let dir = tempfile::tempdir().unwrap();
    encrypted_database(&dir.path().join("old.db"), &key(1));
    let current = Store::open(&dir.path().join("earshot.db"), &key(2)).unwrap();
    let meeting = current.create_meeting("Newer").unwrap().id;
    current
        .insert_transcribed_segment(NewSegment {
            meeting_id: meeting,
            source: Source::Me,
            start_ms: 0,
            end_ms: 1000,
            text: "a newer line".into(),
            language: None,
            speaker: None,
        })
        .unwrap();
    current.set_setting("b", Some("current")).unwrap();
    Two { dir, current }
}

fn titles(store: &Store) -> Vec<(i64, String)> {
    let mut titles: Vec<_> = store
        .list_meetings(None, 100)
        .unwrap()
        .meetings
        .into_iter()
        .map(|meeting| (meeting.id, meeting.title))
        .collect();
    titles.sort();
    titles
}

fn count(store: &Store, table: &str) -> i64 {
    store
        .conn()
        .query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
            row.get(0)
        })
        .unwrap()
}

#[test]
fn keeps_every_meeting_and_gives_the_old_ones_new_numbers() {
    let two = two_databases();

    let merged = two.merge().unwrap();

    assert_eq!((merged.meetings, merged.restore.meeting_offset), (5, 1));
    let expected = [
        (1, "Newer"),
        (2, "Meeting 1"),
        (3, "Meeting 2"),
        (5, "Meeting 4"),
        (6, "Meeting 5"),
        (7, "Meeting 6"),
    ]
    .map(|(id, title)| (id, title.to_owned()));
    assert_eq!(titles(&two.current), expected);
}

#[test]
fn a_meeting_after_a_merge_gets_a_number_that_was_never_used() {
    let two = two_databases();
    two.merge().unwrap();

    assert_eq!(two.current.create_meeting("Next").unwrap().id, 8);
}

#[test]
fn moves_notes_transcripts_summaries_chats_and_marks() {
    let two = two_databases();

    two.merge().unwrap();

    let meeting = two.current.get_meeting(5).unwrap();
    assert_eq!(
        meeting.notes_markdown,
        format!("the {SECRET} takes notes in 4")
    );
    let lines = two.current.list_segments(5).unwrap();
    let texts: Vec<_> = lines.iter().map(|line| line.text.as_str()).collect();
    assert_eq!(
        texts,
        [0, 1, 2, 3].map(|line| format!("Zürich line {line} of 4"))
    );
    assert_eq!(
        two.current
            .latest_summary(5)
            .unwrap()
            .unwrap()
            .body_markdown,
        "Summary of 4"
    );
    assert_eq!(two.current.list_marks(5).unwrap().len(), 1);
    assert_eq!(two.current.list_segments(1).unwrap().len(), 1);
}

#[test]
fn a_chat_answer_still_points_at_its_own_line() {
    let two = two_databases();

    two.merge().unwrap();

    let last_line = two.current.list_segments(5).unwrap().last().unwrap().id;
    let answer = two.current.chat_messages(5).unwrap().remove(0);
    assert!(
        matches!(answer.sources[..], [Citation::Transcript { segment_id, .. }] if segment_id == last_line)
    );
}

#[test]
fn search_finds_old_and_new_meetings() {
    let two = two_databases();

    two.merge().unwrap();

    let found = |query| {
        two.current
            .search_meetings(query, None, 50)
            .unwrap()
            .meetings
            .len()
    };
    assert_eq!(found(SECRET), 5);
    assert_eq!(found("newer"), 1);
}

#[test]
fn keeps_the_current_settings_and_leaves_out_voiceprints_and_models() {
    let two = two_databases();

    two.merge().unwrap();

    assert_eq!(
        two.current.setting("b").unwrap().as_deref(),
        Some("current")
    );
    assert_eq!(two.current.setting("c").unwrap(), None);
    assert_eq!(count(&two.current, "voice_embeddings"), 0);
    assert_eq!(count(&two.current, "models"), 0);
}

#[test]
fn remembers_the_audio_that_still_has_to_move() {
    let two = two_databases();
    assert!(two.current.unfinished_restores().unwrap().is_empty());

    let merged = two.merge().unwrap();

    assert_eq!(
        two.current.unfinished_restores().unwrap(),
        std::slice::from_ref(&merged.restore)
    );
    two.current.finish_restore(&merged.restore).unwrap();
    assert!(two.current.unfinished_restores().unwrap().is_empty());
}

#[test]
fn a_failed_merge_changes_neither_database() {
    let two = two_databases();
    let damage = crate::store::encrypted::connect(&two.old(), &key(1)).unwrap();
    damage
        .execute(
            "UPDATE chat_messages SET sources_json = 'damaged' WHERE id = 5",
            [],
        )
        .unwrap();
    drop(damage);
    let before = (
        titles(&two.current),
        count(&two.current, "transcript_segments"),
    );

    assert!(two.merge().is_err());

    assert_eq!(
        (
            titles(&two.current),
            count(&two.current, "transcript_segments")
        ),
        before
    );
    assert!(two.current.unfinished_restores().unwrap().is_empty());
    assert_eq!(meetings_in(&two.old()), 5);
    assert_eq!(two.current.create_meeting("Next").unwrap().id, 2);
}

fn meetings_in(path: &Path) -> usize {
    titles(&Store::open(path, &key(1)).unwrap()).len()
}

#[test]
fn a_wrong_key_changes_nothing_and_a_later_merge_works() {
    let two = two_databases();

    let wrong = two
        .current
        .merge(&two.old(), &key(9), "earshot-locked-2026-12-26");
    assert!(matches!(wrong, Err(StoreError::KeyDoesNotOpen)));

    assert_eq!(two.merge().unwrap().meetings, 5);
}

#[test]
fn every_table_and_every_reference_has_a_merge_rule() {
    let store = Store::open_in_memory().unwrap();
    let conn = store.conn();
    let names = |sql: &str| -> Vec<String> {
        conn.prepare(sql)
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    };

    assert_eq!(
        names(
            "SELECT name FROM pragma_table_list
             WHERE schema = 'main' AND type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name"
        ),
        [
            "chat_messages",
            "marks",
            "meeting_ids",
            "meetings",
            "models",
            "notes",
            "settings",
            "summaries",
            "transcript_segments",
            "voice_embeddings",
        ],
        "decide in store/merge.rs what a restore does with the new table"
    );
    assert_eq!(
        names(
            "SELECT DISTINCT keys.\"table\" || '.' || keys.\"to\" FROM pragma_table_list AS tables
             JOIN pragma_foreign_key_list(tables.name) AS keys ORDER BY 1"
        ),
        ["meetings.id", "transcript_segments.id"],
        "decide in store/merge.rs how a restore changes the new reference"
    );
}
