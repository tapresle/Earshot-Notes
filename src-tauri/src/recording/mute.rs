use std::borrow::Cow;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Default)]
pub struct Mute(Arc<AtomicBool>);

impl Mute {
    pub fn is_on(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }

    pub fn set(&self, muted: bool) {
        self.0.store(muted, Ordering::Relaxed);
    }
}

pub fn heard(samples: &[f32], muted: bool) -> Cow<'_, [f32]> {
    if muted {
        Cow::Owned(vec![0.0; samples.len()])
    } else {
        Cow::Borrowed(samples)
    }
}

#[cfg(test)]
mod tests;
