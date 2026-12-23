use std::cell::RefCell;
use std::fs;

use super::*;
use crate::store::Source;

#[test]
fn deleting_a_meeting_deletes_its_kept_recordings() {
    let dir = tempfile::tempdir().unwrap();
    let recordings = Recordings::new(dir.path().to_path_buf());
    let store = Store::open_in_memory().unwrap();
    let (gone, kept) = (
        store.create_meeting("Gone").unwrap(),
        store.create_meeting("Kept").unwrap(),
    );
    for id in [gone.id, kept.id] {
        recordings.keep(id, 0, Source::Me).unwrap().finish();
    }

    delete_meeting_in(&store, &Recorder::default(), &recordings, &|_| {}, gone.id).unwrap();

    assert!(!recordings.file_path(gone.id, 0, Source::Me).exists());
    assert!(recordings.file_path(kept.id, 0, Source::Me).exists());
}

#[test]
fn deleting_a_meeting_cancels_its_model_job_even_when_its_recordings_stay() {
    let dir = tempfile::tempdir().unwrap();
    let recordings = Recordings::new(dir.path().to_path_buf());
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Gone").unwrap();
    fs::write(dir.path().join(meeting.id.to_string()), "not a folder").unwrap();
    let cancelled = RefCell::new(Vec::new());

    let result = delete_meeting_in(
        &store,
        &Recorder::default(),
        &recordings,
        &|id| cancelled.borrow_mut().push(id),
        meeting.id,
    );

    assert!(result.is_err());
    assert_eq!(*cancelled.borrow(), [meeting.id]);
}

#[test]
fn a_failed_delete_cancels_no_model_job() {
    let dir = tempfile::tempdir().unwrap();
    let recordings = Recordings::new(dir.path().to_path_buf());
    let store = Store::open_in_memory().unwrap();
    let cancelled = RefCell::new(Vec::new());

    let result = delete_meeting_in(
        &store,
        &Recorder::default(),
        &recordings,
        &|id| cancelled.borrow_mut().push(id),
        42,
    );

    assert!(result.is_err());
    assert!(cancelled.borrow().is_empty());
}
