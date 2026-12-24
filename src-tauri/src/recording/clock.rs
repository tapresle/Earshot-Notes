use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::transcribe::whistle::SAMPLE_RATE;

#[derive(Debug, Clone, Default)]
pub struct AudioClock(Arc<AtomicU64>);

impl AudioClock {
    pub fn reached(&self, samples: u64) {
        self.0.fetch_max(samples, Ordering::Relaxed);
    }

    pub fn ms(&self) -> i64 {
        (self.0.load(Ordering::Relaxed) * 1000 / SAMPLE_RATE as u64) as i64
    }
}

#[cfg(test)]
mod tests;
