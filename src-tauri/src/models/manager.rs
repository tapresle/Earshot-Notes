use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;

use super::KnownModel;
use super::download::{DownloadError, Phase};

#[derive(Debug, Clone, PartialEq)]
pub enum DownloadEvent<T> {
    Progress {
        model_id: String,
        phase: Phase,
    },
    Done(T),
    Failed {
        model_id: String,
        message: String,
        cancelled: bool,
    },
}

#[derive(Debug, thiserror::Error)]
pub enum StartError {
    #[error("{0} is still downloading or being checked")]
    Busy(&'static str),
    #[error("couldn't start the download: {0}")]
    Thread(#[from] std::io::Error),
}

pub type EventSink<T> = Arc<dyn Fn(DownloadEvent<T>) + Send + Sync>;

pub type Job<T> =
    Box<dyn FnOnce(&AtomicBool, &mut dyn FnMut(Phase)) -> Result<T, DownloadError> + Send>;

struct Active {
    model_id: String,
    display_name: &'static str,
    cancel: Arc<AtomicBool>,
    phase: Phase,
}

#[derive(Clone, Default)]
pub struct Downloads {
    active: Arc<Mutex<Option<Active>>>,
}

impl Downloads {
    pub fn start<T: Send + 'static>(
        &self,
        model: &'static KnownModel,
        job: Job<T>,
        on_event: EventSink<T>,
    ) -> Result<(), StartError> {
        let mut active = lock(&self.active);
        if let Some(current) = active.as_ref() {
            return Err(StartError::Busy(current.display_name));
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let slot = self.active.clone();
        let stop = cancel.clone();
        thread::Builder::new()
            .name("model-download".into())
            .spawn(move || {
                let model_id = model.id.to_owned();
                let result = job(&stop, &mut |phase| {
                    if let Some(active) = lock(&slot).as_mut() {
                        active.phase = phase;
                    }
                    on_event(DownloadEvent::Progress {
                        model_id: model_id.clone(),
                        phase,
                    });
                });
                *lock(&slot) = None;
                on_event(match result {
                    Ok(done) => DownloadEvent::Done(done),
                    Err(error) => DownloadEvent::Failed {
                        model_id,
                        cancelled: matches!(error, DownloadError::Cancelled),
                        message: error.to_string(),
                    },
                });
            })?;
        *active = Some(Active {
            model_id: model.id.to_owned(),
            display_name: model.display_name,
            cancel,
            phase: Phase::Downloading {
                received: 0,
                total: model.size_bytes,
            },
        });
        Ok(())
    }

    pub fn cancel(&self) -> bool {
        match lock(&self.active).as_ref() {
            Some(active) => {
                active.cancel.store(true, Ordering::Relaxed);
                true
            }
            None => false,
        }
    }

    pub fn status(&self) -> Option<(String, Phase)> {
        lock(&self.active)
            .as_ref()
            .map(|a| (a.model_id.clone(), a.phase))
    }
}

fn lock(active: &Mutex<Option<Active>>) -> MutexGuard<'_, Option<Active>> {
    active.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests;
