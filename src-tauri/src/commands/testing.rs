use std::sync::Arc;

use crate::recording::{CaptureStarter, IssueSink, Recorder, start_recording};
use crate::recordings::Recordings;
use crate::store::{Source, Store};
use crate::transcribe::worker::{Engine, TranscriptionWorker};

struct HeldCapture {
    _frames: std::sync::mpsc::SyncSender<crate::audio::Buffer>,
}

impl crate::audio::Capture for HeldCapture {}

pub(crate) fn recorder_in_use(store: &Arc<Store>, recordings: &Recordings) -> Recorder {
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
        store,
        &recorder,
        Ok((&worker, Engine::Whistle)),
        meeting.id,
        vec![(Source::Me, starter)],
        issues,
        recordings,
    )
    .unwrap();
    recorder
}
