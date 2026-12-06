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
        self.start_sample * 1000 / SAMPLE_RATE as u64
    }

    pub fn end_ms(&self) -> u64 {
        (self.start_sample + self.samples.len() as u64) * 1000 / SAMPLE_RATE as u64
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
        self.start_sample * 1000 / SAMPLE_RATE as u64
    }

    pub fn end_ms(&self) -> u64 {
        (self.start_sample + self.samples.len() as u64) * 1000 / SAMPLE_RATE as u64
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
            ms: (self.speech_frames * FRAME) as u64 * 1000 / SAMPLE_RATE as u64,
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
mod tests {
    use super::*;

    const RATE: usize = SAMPLE_RATE as usize;

    fn silence(ms: usize) -> Vec<f32> {
        vec![0.0; RATE * ms / 1000]
    }

    fn tone(ms: usize) -> Vec<f32> {
        let period = RATE / 4;
        let gap = RATE * 40 / 1000;
        (0..RATE * ms / 1000)
            .map(|i| {
                if i % period >= period - gap {
                    0.0
                } else {
                    0.3 * (i as f32 * 440.0 * std::f32::consts::TAU / RATE as f32).sin()
                }
            })
            .collect()
    }

    fn concat(parts: &[Vec<f32>]) -> Vec<f32> {
        parts.concat()
    }

    fn quiet(audio: &[f32]) -> Vec<f32> {
        audio.iter().map(|s| s * 0.025).collect()
    }

    fn run(samples: &[f32], push_size: usize) -> Vec<Segment> {
        run_with(MIC_MIN_SPEECH_RMS, samples, push_size)
    }

    fn run_with(min_speech_rms: f32, samples: &[f32], push_size: usize) -> Vec<Segment> {
        let mut chunker = Chunker::new(min_speech_rms);
        let mut segments: Vec<Segment> = samples
            .chunks(push_size)
            .flat_map(|chunk| chunker.push(chunk))
            .collect();
        segments.extend(chunker.finish());
        segments
    }

    #[test]
    fn converts_each_duration_to_its_frame_count() {
        assert_eq!(FRAME, 320);
        assert_eq!(PREROLL_FRAMES, 10);
        assert_eq!(END_SILENCE_FRAMES, 100);
        assert_eq!(TRAILING_SILENCE_FRAMES, 25);
        assert_eq!(LONG_SEGMENT_FRAMES, 1000);
        assert_eq!(LONG_SEGMENT_SILENCE_FRAMES, 8);
        assert_eq!(MAX_SEGMENT_FRAMES, 1400);
        assert_eq!(MIN_SPEECH_FRAMES, 5);
        assert_eq!(INITIAL_SEGMENT_FRAMES, 64);
    }

    #[test]
    fn ignores_silence() {
        assert!(run(&silence(5000), 512).is_empty());
    }

    #[test]
    fn emits_one_segment_for_one_utterance_with_preroll() {
        let audio = concat(&[silence(1000), tone(1500), silence(1000)]);

        let segments = run(&audio, 512);

        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].start_ms(), 800);
        assert!(segments[0].end_ms() >= 2500);
    }

    #[test]
    fn measures_the_speech_in_a_segment() {
        let audio = concat(&[silence(1000), tone(1000), silence(1000)]);

        let speech = run(&audio, 512)[0].speech;

        assert!((780..=1000).contains(&speech.ms), "{speech:?}");
        assert!(speech.margin > 15.0, "{speech:?}");
    }

    #[test]
    fn measures_a_short_burst_as_little_speech() {
        let audio = concat(&[silence(1000), tone(120), silence(1000)]);

        let speech = run(&audio, 512)[0].speech;

        assert!(speech.ms <= 120, "{speech:?}");
    }

    #[test]
    fn measures_a_quiet_speaker_with_a_low_margin() {
        let audio = concat(&[silence(1000), quiet(&tone(1000)), silence(1000)]);

        let speech = run_with(SYSTEM_MIN_SPEECH_RMS, &audio, 512)[0].speech;

        assert!(speech.margin > 1.0 && speech.margin < 2.5, "{speech:?}");
    }

    #[test]
    fn splits_utterances_separated_by_a_pause() {
        let audio = concat(&[tone(1000), silence(2500), tone(1000), silence(1000)]);

        let segments = run(&audio, 512);

        assert_eq!(segments.len(), 2);
        assert_eq!(segments[1].start_ms(), 3300);
    }

    #[test]
    fn keeps_short_pauses_inside_one_segment() {
        let audio = concat(&[tone(1000), silence(200), tone(1000), silence(1000)]);

        assert_eq!(run(&audio, 512).len(), 1);
    }

    #[test]
    fn keeps_a_mid_sentence_pause_inside_one_segment() {
        let audio = concat(&[
            silence(500),
            tone(1000),
            silence(1500),
            tone(1000),
            silence(3000),
        ]);

        assert_eq!(run(&audio, 512).len(), 1);
    }

    #[test]
    fn trims_the_ending_pause_to_half_a_second() {
        let audio = concat(&[silence(1000), tone(1000), silence(3000), tone(1000)]);

        let segments = run(&audio, 512);

        assert_eq!(segments.len(), 2);
        assert_eq!(segments[0].end_ms(), 2460);
    }

    #[test]
    fn trims_the_pause_from_the_segment_flushed_on_finish() {
        let audio = concat(&[silence(1000), tone(1000), silence(1500)]);

        let segments = run(&audio, 512);

        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].end_ms(), 2460);
    }

    #[test]
    fn caps_continuous_speech_under_the_whistle_limit() {
        let audio = concat(&[silence(500), tone(70_000)]);

        let segments = run(&audio, 4096);

        assert_eq!(segments.len(), 3);
        for segment in &segments {
            assert!(segment.samples.len() <= MAX_SEGMENT_FRAMES * FRAME);
        }
        assert_eq!(segments[0].start_ms(), 300);
        for pair in segments.windows(2) {
            assert_eq!(pair[0].end_ms(), pair[1].start_ms());
        }
        assert_eq!(segments[2].end_ms(), 70_500);
    }

    #[test]
    fn picks_up_speech_that_starts_in_the_first_frame_within_two_syllables() {
        let audio = concat(&[tone(1000), silence(1000)]);

        let segments = run(&audio, 512);

        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].start_ms(), 300);
    }

    #[test]
    fn cuts_long_segments_on_a_shorter_pause() {
        let audio = concat(&[tone(21_000), silence(200), tone(2000), silence(1000)]);

        let segments = run(&audio, 512);

        assert_eq!(segments.len(), 2);
        assert!(segments[0].end_ms() < 21_500);
    }

    #[test]
    fn drops_clicks_shorter_than_the_minimum() {
        let audio = concat(&[silence(500), tone(60), silence(1000)]);

        assert!(run(&audio, 512).is_empty());
    }

    #[test]
    fn flushes_the_segment_in_progress_on_finish() {
        let audio = concat(&[silence(500), tone(1000)]);

        let segments = run(&audio, 333);

        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].end_ms(), 1500);
    }

    #[test]
    fn produces_the_same_segments_regardless_of_push_size() {
        let audio = concat(&[
            silence(700),
            tone(1200),
            silence(900),
            tone(800),
            silence(600),
        ]);

        assert_eq!(run(&audio, 1), run(&audio, 7919));
    }

    #[test]
    fn picks_up_quiet_speech_at_the_system_audio_floor() {
        let audio = quiet(&concat(&[silence(1000), tone(1500), silence(1000)]));

        let segments = run_with(SYSTEM_MIN_SPEECH_RMS, &audio, 512);

        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].start_ms(), 800);
    }

    #[test]
    fn ignores_quiet_speech_at_the_microphone_floor() {
        let audio = quiet(&concat(&[silence(1000), tone(1500), silence(1000)]));

        assert!(run_with(MIC_MIN_SPEECH_RMS, &audio, 512).is_empty());
    }

    #[test]
    fn treats_steady_background_noise_as_silence() {
        let mut state = 1u32;
        let noise: Vec<f32> = (0..RATE * 3)
            .map(|_| {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (state >> 8) as f32 / (1u32 << 24) as f32 * 0.07 - 0.035
            })
            .collect();
        let mut audio = noise.clone();
        audio.extend(tone(1000).iter().zip(&noise).map(|(t, n)| t + n));
        audio.extend(&noise);

        let segments = run(&audio, 512);

        assert_eq!(segments.len(), 1);
        assert!(segments[0].start_ms() >= 2500);
    }

    #[test]
    fn has_no_open_segment_in_silence_or_a_click() {
        let mut chunker = Chunker::new(MIC_MIN_SPEECH_RMS);

        chunker.push(&silence(1000));
        assert_eq!(chunker.open(), None);
        chunker.push(&tone(60));
        assert_eq!(chunker.open(), None);
    }

    #[test]
    fn shows_the_open_segment_as_its_closed_form_will_start() {
        let mut chunker = Chunker::new(MIC_MIN_SPEECH_RMS);
        chunker.push(&concat(&[silence(1000), tone(1500)]));

        let open = chunker.open().expect("an open segment");
        assert_eq!(open.start_ms(), 800);
        assert_eq!(open.end_ms(), 2500);
        chunker.push(&silence(2500));
        assert_eq!(chunker.open(), None, "the pause closes it");
    }

    #[test]
    fn trims_a_long_pause_from_the_open_segment() {
        let mut chunker = Chunker::new(MIC_MIN_SPEECH_RMS);
        chunker.push(&concat(&[tone(1000), silence(1500)]));

        let open = chunker.open().expect("still open within the 2 s pause");
        assert_eq!(open.end_ms(), 1460);
    }

    #[test]
    fn reads_stored_sensitivity_and_defaults_to_normal() {
        for level in [Sensitivity::Low, Sensitivity::Normal, Sensitivity::High] {
            assert_eq!(Sensitivity::from_setting(Some(level.as_setting())), level);
        }
        assert_eq!(Sensitivity::from_setting(None), Sensitivity::Normal);
        assert_eq!(Sensitivity::from_setting(Some("loud")), Sensitivity::Normal);
        assert_eq!(Sensitivity::Normal.mic_floor(), MIC_MIN_SPEECH_RMS);
        assert_eq!(Sensitivity::Normal.system_floor(), SYSTEM_MIN_SPEECH_RMS);
    }
}
