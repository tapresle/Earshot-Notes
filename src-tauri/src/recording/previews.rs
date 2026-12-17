use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::transcribe::whistle::SAMPLE_RATE;

const PREVIEW_INTERVAL_SAMPLES: usize = SAMPLE_RATE as usize;

#[derive(Default)]
pub(super) struct Previews {
    since_last: usize,
    shown: Option<u64>,
    last_len: usize,
    pending: Arc<AtomicBool>,
}

impl Previews {
    pub(super) fn heard(&mut self, samples: usize, open: bool) {
        self.since_last = if open { self.since_last + samples } else { 0 };
    }

    pub(super) fn closed(&mut self, open: Option<u64>) -> Option<u64> {
        let shown = self.shown?;
        if open == Some(shown) {
            return None;
        }
        self.shown = None;
        Some(shown)
    }

    pub(super) fn due(&mut self, start: u64, len: usize) -> Option<Arc<AtomicBool>> {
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
