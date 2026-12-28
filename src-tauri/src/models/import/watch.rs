use std::sync::atomic::{AtomicBool, Ordering};

use super::ImportError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase", tag = "step")]
pub enum Step {
    Waiting,
    Checking { done: u64, total: u64 },
    Copying { done: u64, total: u64 },
}

pub struct Watch<'a> {
    cancelled: &'a AtomicBool,
    on_step: &'a (dyn Fn(Step) + Sync),
}

impl<'a> Watch<'a> {
    pub fn new(cancelled: &'a AtomicBool, on_step: &'a (dyn Fn(Step) + Sync)) -> Self {
        Self { cancelled, on_step }
    }

    pub fn report(&self, step: Step) {
        (self.on_step)(step);
    }

    pub fn stop_if_cancelled(&self) -> Result<(), ImportError> {
        if self.cancelled.load(Ordering::Relaxed) {
            Err(ImportError::Cancelled)
        } else {
            Ok(())
        }
    }

    pub fn after_each_part(
        &self,
        total: u64,
        step: fn(u64, u64) -> Step,
    ) -> impl FnMut(usize) -> Result<(), ImportError> {
        let percent = move |done: u64| done * 100 / total.max(1);
        let mut done = 0;
        self.report(step(done, total));
        move |bytes| {
            self.stop_if_cancelled()?;
            let before = percent(done);
            done += bytes as u64;
            if percent(done) > before {
                self.report(step(done, total));
            }
            Ok(())
        }
    }
}
