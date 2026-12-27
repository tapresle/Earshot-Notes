use super::*;
use crate::commands::testing::recorder_in_use;
use crate::recording::stop_recording;
use crate::store::Source;

fn keep_one(recordings: &Recordings) {
    let mut kept = recordings.keep(1, 0, Source::Me).unwrap();
    kept.push(&[0.1; 1600]);
    kept.finish();
}

#[test]
fn deletes_every_recording_and_reports_zero() {
    let dir = tempfile::tempdir().unwrap();
    let recordings = Recordings::new(dir.path().join("recordings"));
    keep_one(&recordings);
    assert!(recordings.total_size().unwrap() > 0);

    assert_eq!(delete_all_in(&Recorder::default(), &recordings).unwrap(), 0);
    assert!(!recordings.root().exists());
}

#[test]
fn refuses_to_delete_recordings_while_recording() {
    let dir = tempfile::tempdir().unwrap();
    let recordings = Recordings::new(dir.path().join("recordings"));
    keep_one(&recordings);
    let store = Arc::new(Store::open_in_memory().unwrap());
    let recorder = recorder_in_use(&store, &recordings);

    let error = delete_all_in(&recorder, &recordings).unwrap_err();

    assert_eq!(error.kind, ErrorKind::Conflict);
    assert!(recordings.file_path(1, 0, Source::Me).exists());
    stop_recording(&store, &recorder).unwrap();
}
