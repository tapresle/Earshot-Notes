mod clock;
pub mod levels;
mod mute;
mod pipeline;
mod previews;

use std::ffi::CString;
use std::sync::mpsc::{SyncSender, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};

use serde::Serialize;

use crate::audio::resample::{ResampleError, To16k};
use crate::audio::{Buffer, Capture, CaptureError, CaptureFormat, ErrorSink};
use crate::chunker::Sensitivity;
use crate::recordings::Recordings;
use crate::store::settings::{KEEP_AUDIO, ON, sensitivity_key};
use crate::store::{Source, Store, StoreError};
use crate::transcribe::worker::{Engine, Request, TranscriptionWorker};
use clock::AudioClock;
use levels::LevelSink;
use mute::Mute;

pub use pipeline::{Pipeline, run_pipeline};

const CAPTURE_BACKLOG: usize = 256;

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

pub fn start_recording(
    store: &Store,
    recorder: &Recorder,
    transcription: Result<(&TranscriptionWorker, Engine), &str>,
    meeting_id: i64,
    sources: Vec<(Source, CaptureStarter)>,
    on_issue: IssueSink,
    recordings: &Recordings,
) -> Result<StartReport, RecordingError> {
    let (worker, engine) = transcription
        .map(|(worker, engine)| (worker.clone(), engine))
        .map_err(|reason| RecordingError::TranscriptionUnavailable(reason.to_owned()))?;
    let mut active = recorder.lock();
    if let Some(current) = active.as_ref() {
        return Err(RecordingError::AlreadyRecording(current.meeting_id));
    }
    let offset_ms = store.recording_offset(meeting_id)?;
    let keep_audio = store.setting(KEEP_AUDIO)?.as_deref() == Some(ON);
    let keywords = store
        .vocabulary()?
        .keywords()
        .and_then(|terms| CString::new(terms).ok())
        .map(Arc::new);

    let mut started = Vec::new();
    let mut report = StartReport::default();
    for (source, start) in sources {
        let sensitivity = sensitivity(store, source)?;
        let (frames_tx, frames) = sync_channel(CAPTURE_BACKLOG);
        let issues = on_issue.clone();
        let sink: ErrorSink =
            Arc::new(move |message| issues(meeting_id, SourceProblem { source, message }));
        let attempt = start(frames_tx, sink).and_then(|(capture, format)| {
            let resampler = To16k::new(format.sample_rate)
                .map_err(|e: ResampleError| CaptureError::Device(e.to_string()))?;
            Ok((capture, format, resampler))
        });
        match attempt {
            Ok((capture, format, resampler)) => {
                started.push((source, capture, format, resampler, frames, sensitivity))
            }
            Err(error) => {
                log::warn!("{source:?} audio couldn't start: {error}");
                report.unavailable.push(SourceProblem {
                    source,
                    message: error.to_string(),
                });
            }
        }
    }
    if started.is_empty() {
        return Err(RecordingError::NoAudio(report.unavailable));
    }
    store.begin_recording(meeting_id)?;
    worker.preload(&engine);

    let mut captures = Vec::new();
    let mut pipelines = Vec::new();
    let clock = AudioClock::default();
    let mute = Mute::default();
    for (source, capture, format, resampler, frames, sensitivity) in started {
        let config = Pipeline::new(source, meeting_id, offset_ms, sensitivity)
            .with_keywords(keywords.clone())
            .with_engine(engine.clone())
            .with_levels(recorder.levels.clone())
            .with_clock(clock.clone())
            .with_mute(match source {
                Source::Me => mute.clone(),
                Source::Them => Mute::default(),
            });
        log::info!(
            "{source:?} speech sensitivity is {sensitivity:?} (floor {} RMS)",
            config.min_speech_rms
        );
        let kept = keep_audio
            .then(|| {
                recordings
                    .keep(meeting_id, offset_ms, source)
                    .inspect_err(|error| {
                        log::error!("couldn't keep {source:?} audio: {error}");
                        on_issue(
                            meeting_id,
                            SourceProblem {
                                source,
                                message: format!(
                                    "this recording's audio couldn't be saved: {error}"
                                ),
                            },
                        );
                    })
                    .ok()
            })
            .flatten();
        let worker = worker.clone();
        let pipeline = thread::Builder::new()
            .name(format!("audio-pipeline-{source:?}"))
            .spawn(move || {
                run_pipeline(frames, format, resampler, config, kept, |request| {
                    let segment = matches!(request, Request::Segment(_));
                    if worker.send(request).is_err() && segment {
                        log::warn!(
                            "dropped a segment for meeting {meeting_id}: the transcription worker stopped"
                        );
                    }
                })
            });
        captures.push(capture);
        match pipeline {
            Ok(handle) => pipelines.push(handle),
            Err(error) => {
                drop(captures);
                for handle in pipelines {
                    let _ = handle.join();
                }
                let _ = store.end_recording(meeting_id);
                return Err(error.into());
            }
        }
    }

    *active = Some(Active {
        meeting_id,
        offset_ms,
        clock,
        captures,
        pipelines,
        mute,
    });
    Ok(report)
}

fn sensitivity(store: &Store, source: Source) -> Result<Sensitivity, StoreError> {
    Ok(Sensitivity::from_setting(
        store.setting(sensitivity_key(source))?.as_deref(),
    ))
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
