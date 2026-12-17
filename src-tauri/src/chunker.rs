use std::collections::VecDeque;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::transcribe::whistle::SAMPLE_RATE;

const FRAME_DURATION: Duration = Duration::from_millis(20);
const FRAME: usize = samples_in(FRAME_DURATION);
const PREROLL_FRAMES: usize = frames_in(Duration::from_millis(200));
const END_SILENCE_FRAMES: usize = frames_in(Duration::from_secs(2));
const TRAILING_SILENCE_FRAMES: usize = frames_in(Duration::from_millis(500));
const LONG_SEGMENT_FRAMES: usize = frames_in(Duration::from_secs(20));
const LONG_SEGMENT_SILENCE_FRAMES: usize = frames_in(Duration::from_millis(160));
const MAX_SEGMENT_FRAMES: usize = frames_in(Duration::from_secs(28));
const MIN_SPEECH_FRAMES: usize = frames_in(Duration::from_millis(100));
const INITIAL_SEGMENT_FRAMES: usize = frames_in(Duration::from_millis(1280));

const NANOS_PER_SECOND: u128 = 1_000_000_000;

const fn samples_in(duration: Duration) -> usize {
    let scaled = SAMPLE_RATE as u128 * duration.as_nanos();
    assert!(
        scaled.is_multiple_of(NANOS_PER_SECOND),
        "the duration must hold a whole number of samples"
    );
    (scaled / NANOS_PER_SECOND) as usize
}

const fn frames_in(duration: Duration) -> usize {
    let nanos = duration.as_nanos();
    assert!(
        nanos.is_multiple_of(FRAME_DURATION.as_nanos()),
        "the duration must hold a whole number of frames"
    );
    (nanos / FRAME_DURATION.as_nanos()) as usize
}

fn ms_in(samples: u64) -> u64 {
    samples * 1000 / SAMPLE_RATE as u64
}

pub const MIC_MIN_SPEECH_RMS: f32 = 0.01;
pub const SYSTEM_MIN_SPEECH_RMS: f32 = 0.003;
const NOISE_MULTIPLIER: f32 = 3.0;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Sensitivity {
    Low,
    #[default]
    Normal,
    High,
}

impl Sensitivity {
    pub fn from_setting(value: Option<&str>) -> Self {
        match value {
            Some("low") => Sensitivity::Low,
            Some("high") => Sensitivity::High,
            _ => Sensitivity::Normal,
        }
    }

    pub fn as_setting(self) -> &'static str {
        match self {
            Sensitivity::Low => "low",
            Sensitivity::Normal => "normal",
            Sensitivity::High => "high",
        }
    }

    pub fn mic_floor(self) -> f32 {
        match self {
            Sensitivity::Low => 0.014,
            Sensitivity::Normal => MIC_MIN_SPEECH_RMS,
            Sensitivity::High => 0.007,
        }
    }

    pub fn system_floor(self) -> f32 {
        match self {
            Sensitivity::Low => 0.0045,
            Sensitivity::Normal => SYSTEM_MIN_SPEECH_RMS,
            Sensitivity::High => 0.002,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    pub start_sample: u64,
    pub samples: Vec<f32>,
    pub speech: Speech,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Speech {
    pub ms: u64,
    pub margin: f32,
}

impl Segment {
    pub fn start_ms(&self) -> u64 {
        ms_in(self.start_sample)
    }

    pub fn end_ms(&self) -> u64 {
        ms_in(self.start_sample + self.samples.len() as u64)
    }
}

pub struct Chunker {
    partial: Vec<f32>,
    preroll: VecDeque<Vec<f32>>,
    current: Option<Current>,
    frames_seen: u64,
    noise_floor: Option<f32>,
    min_speech_rms: f32,
}

struct Current {
    start_sample: u64,
    samples: Vec<f32>,
    frames: usize,
    speech_frames: usize,
    margin_sum: f32,
    silence_run: usize,
}

impl Chunker {
    pub fn new(min_speech_rms: f32) -> Self {
        Self {
            partial: Vec::with_capacity(FRAME),
            preroll: VecDeque::with_capacity(PREROLL_FRAMES),
            current: None,
            frames_seen: 0,
            noise_floor: None,
            min_speech_rms,
        }
    }

    pub fn push(&mut self, samples: &[f32]) -> Vec<Segment> {
        let mut done = Vec::new();
        let mut rest = samples;
        while !rest.is_empty() {
            let take = (FRAME - self.partial.len()).min(rest.len());
            self.partial.extend_from_slice(&rest[..take]);
            rest = &rest[take..];
            if self.partial.len() == FRAME {
                let frame = std::mem::replace(&mut self.partial, Vec::with_capacity(FRAME));
                if let Some(segment) = self.process_frame(frame) {
                    done.push(segment);
                }
            }
        }
        done
    }

    pub fn open(&self) -> Option<OpenSegment<'_>> {
        let current = self.current.as_ref()?;
        let speech = current.speech()?;
        Some(OpenSegment {
            start_sample: current.start_sample,
            samples: &current.samples[..current.kept_len()],
            speech,
        })
    }

    pub fn finish(mut self) -> Option<Segment> {
        if let Some(current) = self.current.as_mut() {
            current.samples.append(&mut self.partial);
        }
        self.current.take().and_then(into_segment)
    }

    fn process_frame(&mut self, frame: Vec<f32>) -> Option<Segment> {
        let frame_start = self.frames_seen * FRAME as u64;
        self.frames_seen += 1;
        let margin = self.speech_margin(&frame);

        let Some(current) = self.current.as_mut() else {
            if let Some(margin) = margin {
                let preroll_frames = self.preroll.len();
                let mut samples = Vec::with_capacity(INITIAL_SEGMENT_FRAMES * FRAME);
                for f in self.preroll.drain(..) {
                    samples.extend_from_slice(&f);
                }
                samples.extend_from_slice(&frame);
                self.current = Some(Current {
                    start_sample: frame_start - (preroll_frames * FRAME) as u64,
                    samples,
                    frames: preroll_frames + 1,
                    speech_frames: 1,
                    margin_sum: margin,
                    silence_run: 0,
                });
            } else {
                if self.preroll.len() == PREROLL_FRAMES {
                    self.preroll.pop_front();
                }
                self.preroll.push_back(frame);
            }
            return None;
        };

        current.samples.extend_from_slice(&frame);
        current.frames += 1;
        if let Some(margin) = margin {
            current.speech_frames += 1;
            current.margin_sum += margin;
            current.silence_run = 0;
        } else {
            current.silence_run += 1;
        }

        let pause_ends_it = current.silence_run >= END_SILENCE_FRAMES
            || (current.frames >= LONG_SEGMENT_FRAMES
                && current.silence_run >= LONG_SEGMENT_SILENCE_FRAMES);
        if pause_ends_it || current.frames >= MAX_SEGMENT_FRAMES {
            return self.current.take().and_then(into_segment);
        }
        None
    }

    fn speech_margin(&mut self, frame: &[f32]) -> Option<f32> {
        let rms = (frame.iter().map(|s| s * s).sum::<f32>() / frame.len() as f32).sqrt();
        let floor = *self.noise_floor.get_or_insert(rms);
        let threshold = self.min_speech_rms.max(floor * NOISE_MULTIPLIER);
        let speech = rms > threshold;
        let rate = match (speech, rms < floor) {
            (_, true) => 0.5,
            (false, false) => 0.02,
            (true, false) => 0.0005,
        };
        self.noise_floor = Some(floor + (rms - floor) * rate);
        speech.then_some(rms / threshold)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OpenSegment<'a> {
    pub start_sample: u64,
    pub samples: &'a [f32],
    pub speech: Speech,
}

impl OpenSegment<'_> {
    pub fn start_ms(&self) -> u64 {
        ms_in(self.start_sample)
    }

    pub fn end_ms(&self) -> u64 {
        ms_in(self.start_sample + self.samples.len() as u64)
    }
}

impl Current {
    fn kept_len(&self) -> usize {
        if self.silence_run > TRAILING_SILENCE_FRAMES {
            (self.frames - self.silence_run + TRAILING_SILENCE_FRAMES) * FRAME
        } else {
            self.samples.len()
        }
    }

    fn speech(&self) -> Option<Speech> {
        (self.speech_frames >= MIN_SPEECH_FRAMES).then(|| Speech {
            ms: ms_in((self.speech_frames * FRAME) as u64),
            margin: self.margin_sum / self.speech_frames as f32,
        })
    }
}

fn into_segment(mut current: Current) -> Option<Segment> {
    let speech = current.speech()?;
    current.samples.truncate(current.kept_len());
    Some(Segment {
        start_sample: current.start_sample,
        samples: current.samples,
        speech,
    })
}

#[cfg(test)]
mod tests;
