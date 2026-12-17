use super::*;
use crate::recording::{CaptureStarter, IssueSink, start_recording, stop_recording};
use crate::store::Source;
use crate::transcribe::worker::{Engine, TranscriptionWorker};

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
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Live").unwrap();
    let recorder = Recorder::default();
    let (worker, _jobs) = TranscriptionWorker::from_queue();
    let starter: CaptureStarter = Box::new(|tx, _| {
        Ok((
            Box::new(HeldCapture { _frames: tx }),
            crate::audio::CaptureFormat {
                sample_rate: 48_000,
                channels: 1,
            },
        ))
    });
    let issues: IssueSink = Arc::new(|_, _| {});
    start_recording(
        &store,
        &recorder,
        Ok((&worker, Engine::Whistle)),
        meeting.id,
        vec![(Source::Me, starter)],
        issues,
        &recordings,
    )
    .unwrap();

    let error = delete_all_in(&recorder, &recordings).unwrap_err();

    assert_eq!(error.kind, ErrorKind::Conflict);
    assert!(recordings.file_path(1, 0, Source::Me).exists());
    stop_recording(&store, &recorder).unwrap();
}

struct HeldCapture {
    _frames: std::sync::mpsc::SyncSender<crate::audio::Buffer>,
}
impl crate::audio::Capture for HeldCapture {}
