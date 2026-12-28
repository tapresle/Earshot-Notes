use std::ffi::CString;
use std::io;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, sync_channel};
use std::thread::{self, JoinHandle};

use super::clock::AudioClock;
use super::levels::LevelSink;
use super::mute::Mute;
use super::pipeline::{Pipeline, run_pipeline};
use super::{
    Active, CaptureStarter, IssueSink, Recorder, RecordingError, SourceProblem, StartReport,
};
use crate::audio::resample::{ResampleError, To16k};
use crate::audio::{Buffer, Capture, CaptureError, CaptureFormat, ErrorSink};
use crate::chunker::Sensitivity;
use crate::recordings::{KeptAudio, Recordings};
use crate::store::settings::{KEEP_AUDIO, sensitivity_key};
use crate::store::{Source, Store, StoreError};
use crate::transcribe::worker::{Engine, Request, TranscriptionWorker};

const CAPTURE_BACKLOG: usize = 256;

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
        .map_err(|reason| RecordingError::TranscriptionUnavailable(reason.to_owned()))?;
    let mut active = recorder.lock();
    if let Some(current) = active.as_ref() {
        return Err(RecordingError::AlreadyRecording(current.meeting_id));
    }
    let recording = NewRecording {
        meeting_id,
        offset_ms: store.recording_offset(meeting_id)?,
        kept_in: store.switch(KEEP_AUDIO)?.then_some(recordings),
        keywords: keywords(store)?,
        worker,
        engine,
        levels: recorder.levels.clone(),
        clock: AudioClock::default(),
        mute: Mute::default(),
        on_issue,
    };
    let (opened, report) = recording.open_sources(store, sources)?;
    if opened.is_empty() {
        return Err(RecordingError::NoAudio(report.unavailable));
    }
    store.begin_recording(meeting_id)?;
    worker.preload(&recording.engine);

    let mut captures = Vec::new();
    let mut pipelines = Vec::new();
    for OpenSource { capture, input } in opened {
        let pipeline = recording.spawn_pipeline(input);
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
        offset_ms: recording.offset_ms,
        clock: recording.clock,
        captures,
        pipelines,
        mute: recording.mute,
    });
    Ok(report)
}

fn keywords(store: &Store) -> Result<Option<Arc<CString>>, StoreError> {
    Ok(store
        .vocabulary()?
        .keywords()
        .and_then(|terms| CString::new(terms).ok())
        .map(Arc::new))
}

fn sensitivity(store: &Store, source: Source) -> Result<Sensitivity, StoreError> {
    Ok(Sensitivity::from_setting(
        store.setting(sensitivity_key(source))?.as_deref(),
    ))
}

struct OpenSource {
    capture: Box<dyn Capture>,
    input: SourceInput,
}

struct SourceInput {
    source: Source,
    sensitivity: Sensitivity,
    frames: Receiver<Buffer>,
    format: CaptureFormat,
    resampler: To16k,
}

struct NewRecording<'a> {
    meeting_id: i64,
    offset_ms: i64,
    kept_in: Option<&'a Recordings>,
    keywords: Option<Arc<CString>>,
    worker: &'a TranscriptionWorker,
    engine: Engine,
    levels: Option<LevelSink>,
    clock: AudioClock,
    mute: Mute,
    on_issue: IssueSink,
}

impl NewRecording<'_> {
    fn open_sources(
        &self,
        store: &Store,
        sources: Vec<(Source, CaptureStarter)>,
    ) -> Result<(Vec<OpenSource>, StartReport), StoreError> {
        let mut opened = Vec::new();
        let mut report = StartReport::default();
        for (source, start) in sources {
            let sensitivity = sensitivity(store, source)?;
            match self.open_source(source, sensitivity, start) {
                Ok(open_source) => opened.push(open_source),
                Err(error) => {
                    log::warn!("{source:?} audio couldn't start: {error}");
                    report.unavailable.push(SourceProblem {
                        source,
                        message: error.to_string(),
                    });
                }
            }
        }
        Ok((opened, report))
    }

    fn open_source(
        &self,
        source: Source,
        sensitivity: Sensitivity,
        start: CaptureStarter,
    ) -> Result<OpenSource, CaptureError> {
        let (frames_tx, frames) = sync_channel(CAPTURE_BACKLOG);
        let (on_issue, meeting_id) = (self.on_issue.clone(), self.meeting_id);
        let sink: ErrorSink =
            Arc::new(move |message| on_issue(meeting_id, SourceProblem { source, message }));
        let (capture, format) = start(frames_tx, sink)?;
        let resampler = To16k::new(format.sample_rate)
            .map_err(|e: ResampleError| CaptureError::Device(e.to_string()))?;
        Ok(OpenSource {
            capture,
            input: SourceInput {
                source,
                sensitivity,
                frames,
                format,
                resampler,
            },
        })
    }

    fn spawn_pipeline(&self, input: SourceInput) -> io::Result<JoinHandle<()>> {
        let SourceInput {
            source,
            sensitivity,
            frames,
            format,
            resampler,
        } = input;
        let config = self.configured_pipeline(source, sensitivity);
        let kept = self.keep_audio(source);
        let worker = self.worker.clone();
        let meeting_id = self.meeting_id;
        thread::Builder::new()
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
            })
    }

    fn configured_pipeline(&self, source: Source, sensitivity: Sensitivity) -> Pipeline {
        let pipeline = Pipeline::new(source, self.meeting_id, self.offset_ms, sensitivity)
            .with_keywords(self.keywords.clone())
            .with_engine(self.engine.clone())
            .with_levels(self.levels.clone())
            .with_clock(self.clock.clone())
            .with_mute(match source {
                Source::Me => self.mute.clone(),
                Source::Them => Mute::default(),
            });
        log::info!(
            "{source:?} speech sensitivity is {sensitivity:?} (floor {} RMS)",
            pipeline.min_speech_rms
        );
        pipeline
    }

    fn keep_audio(&self, source: Source) -> Option<KeptAudio> {
        self.kept_in?
            .keep(self.meeting_id, self.offset_ms, source)
            .inspect_err(|error| {
                log::error!("couldn't keep {source:?} audio: {error}");
                let message = format!("this recording's audio couldn't be saved: {error}");
                (self.on_issue)(self.meeting_id, SourceProblem { source, message });
            })
            .ok()
    }
}
