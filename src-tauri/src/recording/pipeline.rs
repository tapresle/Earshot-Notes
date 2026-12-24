use std::ffi::CString;
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use super::clock::AudioClock;
use super::levels::{LevelMeter, LevelSink};
use super::mute::{self, Mute};
use super::previews::Previews;
use crate::audio::resample::To16k;
use crate::audio::{Buffer, CaptureFormat, downmix};
use crate::chunker::{Chunker, Segment, Sensitivity};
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
        levels,
        mute,
        clock,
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
    let mut meter = LevelMeter::default();
    let mut heard_samples = 0;
    let mut push = |samples: &[f32]| {
        heard_samples += samples.len() as u64;
        clock.reached(heard_samples);
        let samples = &*mute::heard(samples, mute.is_on());
        if let Some(kept) = kept.as_mut() {
            kept.push(samples);
        }
        if let Some(LevelSink(send)) = &levels {
            for rms in meter.push(samples) {
                send(source, rms);
            }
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
