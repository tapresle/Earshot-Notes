use std::cell::Cell;

use super::*;
use crate::store::{NewSegment, Source};
use crate::voices::job::EMBEDDINGS_KEPT_MS;

const HOUR_MS: i64 = 60 * 60 * 1000;

struct Clock(Cell<i64>);

impl Clock {
    fn at(now_ms: i64) -> Self {
        Clock(Cell::new(now_ms))
    }

    fn check_after(&self, store: &Store, waited_ms: i64) {
        delete_after_wait(
            store,
            || self.0.get(),
            || self.0.set(self.0.get() + waited_ms),
        );
    }
}

fn meeting_with_voiceprint(store: &Store, started_at: i64, ended_at: i64) -> i64 {
    let meeting = store.create_meeting("Sync").unwrap();
    let segment = store
        .insert_segment(NewSegment {
            meeting_id: meeting.id,
            source: Source::Them,
            start_ms: 0,
            end_ms: 1_000,
            text: "Hello there.".into(),
            language: None,
            speaker: Some("Ava Stone".into()),
        })
        .unwrap();
    store.save_voice_embedding(segment.id, &[1.0]).unwrap();
    store.set_meeting_times(meeting.id, started_at, ended_at);
    meeting.id
}

fn has_voiceprint(store: &Store, meeting_id: i64) -> bool {
    !store.voice_lines(meeting_id).unwrap().is_empty()
}

#[test]
fn deletes_a_voiceprint_at_the_first_check_after_a_day_and_keeps_the_name() {
    let store = Store::open_in_memory().unwrap();
    let meeting = meeting_with_voiceprint(&store, 0, HOUR_MS);
    let clock = Clock::at(EMBEDDINGS_KEPT_MS - HOUR_MS);

    clock.check_after(&store, HOUR_MS);
    assert!(has_voiceprint(&store, meeting));

    clock.check_after(&store, HOUR_MS);
    assert!(!has_voiceprint(&store, meeting));
    assert_eq!(
        store.list_segments(meeting).unwrap()[0].speaker.as_deref(),
        Some("Ava Stone")
    );
}

#[test]
fn the_first_check_after_days_of_sleep_deletes_every_old_voiceprint() {
    let store = Store::open_in_memory().unwrap();
    let days_of_sleep = 3 * EMBEDDINGS_KEPT_MS;
    let first = meeting_with_voiceprint(&store, 0, HOUR_MS);
    let second = meeting_with_voiceprint(&store, 2 * HOUR_MS, 3 * HOUR_MS);

    Clock::at(4 * HOUR_MS).check_after(&store, days_of_sleep);

    assert!(!has_voiceprint(&store, first));
    assert!(!has_voiceprint(&store, second));
}

#[test]
fn a_stop_just_before_sleep_keeps_its_voiceprints_for_one_more_wait() {
    let store = Store::open_in_memory().unwrap();
    let clock = Clock::at(HOUR_MS);
    let stopped = meeting_with_voiceprint(&store, 0, HOUR_MS + 1);

    clock.check_after(&store, 3 * EMBEDDINGS_KEPT_MS);
    assert!(has_voiceprint(&store, stopped));

    clock.check_after(&store, HOUR_MS);
    assert!(!has_voiceprint(&store, stopped));
}

#[test]
fn never_deletes_during_a_recording() {
    let store = Store::open_in_memory().unwrap();
    let meeting = meeting_with_voiceprint(&store, 0, HOUR_MS);
    store.begin_recording(meeting).unwrap();

    Clock::at(2 * EMBEDDINGS_KEPT_MS).check_after(&store, HOUR_MS);

    assert!(has_voiceprint(&store, meeting));
}

#[test]
fn a_check_works_after_a_check_that_failed() {
    let store = Store::open_in_memory().unwrap();
    let meeting = meeting_with_voiceprint(&store, 0, HOUR_MS);
    let clock = Clock::at(2 * EMBEDDINGS_KEPT_MS);

    store.hide_voice_embeddings();
    clock.check_after(&store, HOUR_MS);
    store.show_voice_embeddings();
    assert!(has_voiceprint(&store, meeting));

    clock.check_after(&store, HOUR_MS);
    assert!(!has_voiceprint(&store, meeting));
}
