mod clock;
pub mod levels;
mod mute;
mod pipeline;
mod previews;
mod start;

use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;

use serde::Serialize;

use crate::audio::{Buffer, Capture, CaptureError, CaptureFormat, ErrorSink};
use crate::store::{Source, Store, StoreError};
use clock::AudioClock;
use levels::LevelSink;
use mute::Mute;

pub use pipeline::{Pipeline, run_pipeline};
pub use start::start_recording;

#[derive(Debug, thiserror::Error)]
pub enum RecordingError {
    #[error("another meeting is already recording; stop it first")]
    AlreadyRecording(i64),
    #[error("transcription is unavailable: {0}")]
    TranscriptionUnavailable(String),
    #[error("couldn't record any audio: {}", describe(.0))]
    NoAudio(Vec<SourceProblem>),
    #[error("couldn't start the audio pipeline: {0}")]
    Thread(#[from] std::io::Error),
    #[error(transparent)]
    Store(#[from] StoreError),
}

#[derive(Debug, thiserror::Error)]
#[error("nothing is recording")]
pub struct NotRecording;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceProblem {
    pub source: Source,
    pub message: String,
}

fn describe(problems: &[SourceProblem]) -> String {
    problems
        .iter()
        .map(|p| p.message.as_str())
        .collect::<Vec<_>>()
        .join("; ")
}

#[derive(Debug, Default, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartReport {
    pub unavailable: Vec<SourceProblem>,
}

pub type CaptureStart = Result<(Box<dyn Capture>, CaptureFormat), CaptureError>;

pub type CaptureStarter = Box<dyn FnOnce(SyncSender<Buffer>, ErrorSink) -> CaptureStart + Send>;

pub type IssueSink = Arc<dyn Fn(i64, SourceProblem) + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    pub meeting_id: i64,
    pub at_ms: i64,
}

#[derive(Default)]
pub struct Recorder {
    active: Mutex<Option<Active>>,
    levels: Option<LevelSink>,
}

struct Active {
    meeting_id: i64,
    offset_ms: i64,
    clock: AudioClock,
    captures: Vec<Box<dyn Capture>>,
    pipelines: Vec<JoinHandle<()>>,
    mute: Mute,
}

impl Recorder {
    pub fn with_levels(levels: LevelSink) -> Self {
        Recorder {
            active: Mutex::default(),
            levels: Some(levels),
        }
    }

    pub fn active_meeting(&self) -> Option<i64> {
        self.lock().as_ref().map(|a| a.meeting_id)
    }

    pub fn set_muted(&self, muted: bool, announce: impl FnOnce(i64)) -> Result<(), NotRecording> {
        let active = self.lock();
        let active = active.as_ref().ok_or(NotRecording)?;
        active.mute.set(muted);
        announce(active.meeting_id);
        Ok(())
    }

    pub fn moment(&self) -> Result<Moment, NotRecording> {
        let active = self.lock();
        let active = active.as_ref().ok_or(NotRecording)?;
        Ok(Moment {
            meeting_id: active.meeting_id,
            at_ms: active.offset_ms + active.clock.ms(),
        })
    }

    pub fn muted(&self) -> bool {
        self.lock().as_ref().is_some_and(|a| a.mute.is_on())
    }

    pub fn unmute(&self, announce: impl FnOnce(i64)) {
        let active = self.lock();
        let Some(active) = active.as_ref().filter(|a| a.mute.is_on()) else {
            return;
        };
        active.mute.set(false);
        announce(active.meeting_id);
    }

    fn lock(&self) -> MutexGuard<'_, Option<Active>> {
        self.active.lock().unwrap_or_else(|e| e.into_inner())
    }
}

pub fn stop_recording(store: &Store, recorder: &Recorder) -> Result<Option<i64>, RecordingError> {
    let Some(active) = recorder.lock().take() else {
        return Ok(None);
    };
    finish(store, active).map(Some)
}

pub fn stop_recording_of(
    store: &Store,
    recorder: &Recorder,
    meeting_id: i64,
) -> Result<Option<i64>, RecordingError> {
    let active = {
        let mut active = recorder.lock();
        if active.as_ref().map(|a| a.meeting_id) != Some(meeting_id) {
            return Ok(None);
        }
        active.take()
    };
    match active {
        Some(active) => finish(store, active).map(Some),
        None => Ok(None),
    }
}

fn finish(store: &Store, active: Active) -> Result<i64, RecordingError> {
    drop(active.captures);
    for pipeline in active.pipelines {
        if pipeline.join().is_err() {
            log::error!(
                "an audio pipeline for meeting {} panicked",
                active.meeting_id
            );
        }
    }
    store.end_recording(active.meeting_id)?;
    Ok(active.meeting_id)
}

#[cfg(test)]
mod tests;
