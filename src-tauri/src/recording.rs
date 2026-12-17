use std::ffi::CString;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};

use serde::Serialize;

use crate::audio::resample::{ResampleError, To16k};
use crate::audio::{Buffer, Capture, CaptureError, CaptureFormat, ErrorSink, downmix};
use crate::chunker::{Chunker, Segment, Sensitivity};
use crate::recordings::{KeptAudio, Recordings};
use crate::store::settings::{KEEP_AUDIO, ON, sensitivity_key};
use crate::store::{Source, Store, StoreError};
use crate::transcribe::whistle::SAMPLE_RATE;
use crate::transcribe::worker::{Engine, Job, Request, TranscriptionWorker};

const CAPTURE_BACKLOG: usize = 256;
const PREVIEW_INTERVAL_SAMPLES: usize = SAMPLE_RATE as usize;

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

#[derive(Default)]
pub struct Recorder {
    active: Mutex<Option<Active>>,
}

struct Active {
    meeting_id: i64,
    captures: Vec<Box<dyn Capture>>,
    pipelines: Vec<JoinHandle<()>>,
}

impl Recorder {
    pub fn active_meeting(&self) -> Option<i64> {
        self.lock().as_ref().map(|a| a.meeting_id)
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
    for (source, capture, format, resampler, frames, sensitivity) in started {
        let config = Pipeline::new(source, meeting_id, offset_ms, sensitivity)
            .with_keywords(keywords.clone())
            .with_engine(engine.clone());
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
        captures,
        pipelines,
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

#[derive(Debug, Clone)]
pub struct Pipeline {
    pub source: Source,
    pub meeting_id: i64,
    pub offset_ms: i64,
    pub min_speech_rms: f32,
    pub keywords: Option<Arc<CString>>,
    pub engine: Engine,
}

impl Pipeline {
    pub fn new(source: Source, meeting_id: i64, offset_ms: i64, sensitivity: Sensitivity) -> Self {
        let min_speech_rms = match source {
            Source::Me => sensitivity.mic_floor(),
            Source::Them => sensitivity.system_floor(),
        };
        Pipeline {
            source,
            meeting_id,
            offset_ms,
            min_speech_rms,
            keywords: None,
            engine: Engine::Whistle,
        }
    }

    pub fn with_keywords(mut self, keywords: Option<Arc<CString>>) -> Self {
        self.keywords = keywords;
        self
    }

    pub fn with_engine(mut self, engine: Engine) -> Self {
        self.engine = engine;
        self
    }
}

pub fn run_pipeline(
    frames: Receiver<Buffer>,
    format: CaptureFormat,
    resampler: To16k,
    pipeline: Pipeline,
    mut kept: Option<KeptAudio>,
    mut submit: impl FnMut(Request),
) {
    let Pipeline {
        source,
        meeting_id,
        offset_ms,
        min_speech_rms,
        keywords,
        engine,
    } = pipeline;
    let mut chunker = Chunker::new(min_speech_rms);
    let job = |start_ms: u64, end_ms: u64, samples: Vec<f32>, speech| Job {
        meeting_id,
        source,
        start_ms: offset_ms + start_ms as i64,
        end_ms: offset_ms + end_ms as i64,
        samples,
        speech,
        keywords: keywords.clone(),
        engine: engine.clone(),
    };
    let segment_request = |segment: Segment| {
        let (start, end) = (segment.start_ms(), segment.end_ms());
        Request::Segment(job(start, end, segment.samples, segment.speech))
    };
    let clear_request = |start_ms: u64| Request::ClearPreview {
        meeting_id,
        source,
        start_ms: offset_ms + start_ms as i64,
    };
    let mut previews = Previews::default();
    let mut push = |samples: &[f32]| {
        if let Some(kept) = kept.as_mut() {
            kept.push(samples);
        }
        for segment in chunker.push(samples) {
            submit(segment_request(segment));
        }
        let open = chunker.open();
        previews.heard(samples.len(), open.is_some());
        if let Some(start_ms) = previews.closed(open.map(|o| o.start_ms())) {
            submit(clear_request(start_ms));
        }
        if let Some(open) = open
            && let Some(pending) = previews.due(open.start_ms(), open.samples.len())
        {
            let preview = job(
                open.start_ms(),
                open.end_ms(),
                open.samples.to_vec(),
                open.speech,
            );
            submit(Request::Preview {
                job: preview,
                pending,
            });
        }
    };
    let mut rate = resampler.input_rate();
    let mut resampler = Some(resampler);
    for buffer in frames {
        if buffer.sample_rate != rate {
            log::info!(
                "{source:?} audio changed from {rate} Hz to {} Hz",
                buffer.sample_rate
            );
            if let Some(previous) = resampler.take() {
                push(&previous.finish());
            }
            resampler = To16k::new(buffer.sample_rate)
                .inspect_err(|e| {
                    log::error!("{source:?} audio is skipped until its rate changes: {e}")
                })
                .ok();
            rate = buffer.sample_rate;
        }
        let Some(resampler) = resampler.as_mut() else {
            continue;
        };
        let mono = downmix(&buffer.samples, format.channels as usize);
        push(&resampler.process(&mono));
    }
    if let Some(segment) = chunker.finish() {
        submit(segment_request(segment));
    }
    if let Some(start_ms) = previews.closed(None) {
        submit(clear_request(start_ms));
    }
    if let Some(kept) = kept {
        kept.finish();
    }
}

#[derive(Default)]
struct Previews {
    since_last: usize,
    shown: Option<u64>,
    last_len: usize,
    pending: Arc<AtomicBool>,
}

impl Previews {
    fn heard(&mut self, samples: usize, open: bool) {
        self.since_last = if open { self.since_last + samples } else { 0 };
    }

    fn closed(&mut self, open: Option<u64>) -> Option<u64> {
        let shown = self.shown?;
        if open == Some(shown) {
            return None;
        }
        self.shown = None;
        Some(shown)
    }

    fn due(&mut self, start: u64, len: usize) -> Option<Arc<AtomicBool>> {
        if self.since_last < PREVIEW_INTERVAL_SAMPLES
            || self.pending.load(Ordering::Acquire)
            || (self.shown == Some(start) && self.last_len == len)
        {
            return None;
        }
        self.since_last = 0;
        self.shown = Some(start);
        self.last_len = len;
        self.pending.store(true, Ordering::Release);
        Some(self.pending.clone())
    }
}

#[cfg(test)]
mod tests;
