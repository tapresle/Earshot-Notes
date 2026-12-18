use std::fmt;
use std::sync::Arc;

use crate::store::Source;
use crate::transcribe::whistle::SAMPLE_RATE;

pub const LEVELS_PER_SECOND: usize = 5;
const INTERVAL_SAMPLES: usize = SAMPLE_RATE as usize / LEVELS_PER_SECOND;

#[derive(Clone)]
pub struct LevelSink(pub Arc<dyn Fn(Source, f32) + Send + Sync>);

impl fmt::Debug for LevelSink {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("LevelSink")
    }
}

#[derive(Default)]
pub struct LevelMeter {
    sum_of_squares: f64,
    samples: usize,
}

impl LevelMeter {
    pub fn push(&mut self, samples: &[f32]) -> Vec<f32> {
        let mut levels = Vec::new();
        for sample in samples {
            self.sum_of_squares += f64::from(sample * sample);
            self.samples += 1;
            if self.samples == INTERVAL_SAMPLES {
                levels.push((self.sum_of_squares / INTERVAL_SAMPLES as f64).sqrt() as f32);
                *self = LevelMeter::default();
            }
        }
        levels
    }
}

#[cfg(test)]
mod tests;
