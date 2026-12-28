use std::ffi::CString;
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use super::clock::AudioClock;
use super::levels::{LevelMeter, LevelSink};
use super::mute::{self, Mute};
use super::previews::Previews;
use crate::audio::resample::To16k;
use crate::audio::{Buffer, CaptureFormat, downmix};
use crate::chunker::{Chunker, Segment, Sensitivity, Speech};
use crate::recordings::KeptAudio;
use crate::store::Source;
use crate::transcribe::worker::{Engine, Job, Request};

#[derive(Debug, Clone)]
pub struct Pipeline {
    pub source: Source,
    pub meeting_id: i64,
    pub offset_ms: i64,
    pub min_speech_rms: f32,
    pub keywords: Option<Arc<CString>>,
    pub engine: Engine,
    pub levels: Option<LevelSink>,
    pub mute: Mute,
    pub clock: AudioClock,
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
            levels: None,
            mute: Mute::default(),
            clock: AudioClock::default(),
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

    pub fn with_levels(mut self, levels: Option<LevelSink>) -> Self {
        self.levels = levels;
        self
    }

    pub fn with_clock(mut self, clock: AudioClock) -> Self {
        self.clock = clock;
        self
    }

    pub fn with_mute(mut self, mute: Mute) -> Self {
        self.mute = mute;
        self
    }

    fn job(&self, start_ms: u64, end_ms: u64, samples: Vec<f32>, speech: Speech) -> Job {
        Job {
            meeting_id: self.meeting_id,
            source: self.source,
            start_ms: self.offset_ms + start_ms as i64,
            end_ms: self.offset_ms + end_ms as i64,
            samples,
            speech,
            keywords: self.keywords.clone(),
            engine: self.engine.clone(),
        }
    }

    fn segment_request(&self, segment: Segment) -> Request {
        let (start, end) = (segment.start_ms(), segment.end_ms());
        Request::Segment(self.job(start, end, segment.samples, segment.speech))
    }

    fn clear_request(&self, start_ms: u64) -> Request {
        Request::ClearPreview {
            meeting_id: self.meeting_id,
            source: self.source,
            start_ms: self.offset_ms + start_ms as i64,
        }
    }
}

pub fn run_pipeline(
    frames: Receiver<Buffer>,
    format: CaptureFormat,
    resampler: To16k,
    pipeline: Pipeline,
    kept: Option<KeptAudio>,
    submit: impl FnMut(Request),
) {
    let mut resampling = Resampling::new(pipeline.source, format, resampler);
    let mut listener = Listener::new(pipeline, kept, submit);
    for buffer in frames {
        if let Some(rest) = resampling.follow_rate(buffer.sample_rate) {
            listener.hear(&rest);
        }
        if let Some(samples) = resampling.resampled(&buffer.samples) {
            listener.hear(&samples);
        }
    }
    listener.finish();
}

struct Resampling {
    source: Source,
    channels: usize,
    rate: u32,
    resampler: Option<To16k>,
}

impl Resampling {
    fn new(source: Source, format: CaptureFormat, resampler: To16k) -> Self {
        Self {
            source,
            channels: format.channels as usize,
            rate: resampler.input_rate(),
            resampler: Some(resampler),
        }
    }

    fn follow_rate(&mut self, rate: u32) -> Option<Vec<f32>> {
        if rate == self.rate {
            return None;
        }
        let source = self.source;
        log::info!(
            "{source:?} audio changed from {} Hz to {rate} Hz",
            self.rate
        );
        let rest = self.resampler.take().map(To16k::finish);
        self.resampler = To16k::new(rate)
            .inspect_err(|e| log::error!("{source:?} audio is skipped until its rate changes: {e}"))
            .ok();
        self.rate = rate;
        rest
    }

    fn resampled(&mut self, samples: &[f32]) -> Option<Vec<f32>> {
        let resampler = self.resampler.as_mut()?;
        Some(resampler.process(&downmix(samples, self.channels)))
    }
}

struct Listener<Submit> {
    pipeline: Pipeline,
    kept: Option<KeptAudio>,
    submit: Submit,
    chunker: Chunker,
    previews: Previews,
    meter: LevelMeter,
    heard_samples: u64,
}

impl<Submit: FnMut(Request)> Listener<Submit> {
    fn new(pipeline: Pipeline, kept: Option<KeptAudio>, submit: Submit) -> Self {
        Self {
            chunker: Chunker::new(pipeline.min_speech_rms),
            pipeline,
            kept,
            submit,
            previews: Previews::default(),
            meter: LevelMeter::default(),
            heard_samples: 0,
        }
    }

    fn hear(&mut self, samples: &[f32]) {
        self.heard_samples += samples.len() as u64;
        self.pipeline.clock.reached(self.heard_samples);
        let samples = &*mute::heard(samples, self.pipeline.mute.is_on());
        if let Some(kept) = self.kept.as_mut() {
            kept.push(samples);
        }
        if let Some(LevelSink(send)) = &self.pipeline.levels {
            for rms in self.meter.push(samples) {
                send(self.pipeline.source, rms);
            }
        }
        for segment in self.chunker.push(samples) {
            (self.submit)(self.pipeline.segment_request(segment));
        }
        self.update_preview(samples.len());
    }

    fn update_preview(&mut self, new_samples: usize) {
        let open = self.chunker.open();
        self.previews.heard(new_samples, open.is_some());
        if let Some(start_ms) = self.previews.closed(open.map(|o| o.start_ms())) {
            (self.submit)(self.pipeline.clear_request(start_ms));
        }
        if let Some(open) = open
            && let Some(pending) = self.previews.due(open.start_ms(), open.samples.len())
        {
            let job = self.pipeline.job(
                open.start_ms(),
                open.end_ms(),
                open.samples.to_vec(),
                open.speech,
            );
            (self.submit)(Request::Preview { job, pending });
        }
    }

    fn finish(mut self) {
        if let Some(segment) = self.chunker.finish() {
            (self.submit)(self.pipeline.segment_request(segment));
        }
        if let Some(start_ms) = self.previews.closed(None) {
            (self.submit)(self.pipeline.clear_request(start_ms));
        }
        if let Some(kept) = self.kept {
            kept.finish();
        }
    }
}
