mod engines;
mod inbox;
mod run;

use std::ffi::CString;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::Duration;

use serde::Serialize;

use super::whistle::{Transcription, WhistleError};
use crate::chunker::Speech;
use crate::store::Source;
use engines::{Engines, load_whistle};
use inbox::Inbox;
use run::WorkerThread;

#[derive(Debug, Clone, PartialEq)]
pub struct Job {
    pub meeting_id: i64,
    pub source: Source,
    pub start_ms: i64,
    pub end_ms: i64,
    pub samples: Vec<f32>,
    pub speech: Speech,
    pub keywords: Option<Arc<CString>>,
    pub engine: Engine,
}

#[derive(Debug)]
pub enum Request {
    Segment(Job),
    Preview {
        job: Job,
        pending: Arc<AtomicBool>,
    },
    ClearPreview {
        meeting_id: i64,
        source: Source,
        start_ms: i64,
    },
}

impl Request {
    fn closes(&self, source: Source) -> bool {
        match self {
            Request::Segment(job) => job.source == source,
            Request::ClearPreview { source: s, .. } => *s == source,
            Request::Preview { .. } => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub meeting_id: i64,
    pub source: Source,
    pub start_ms: i64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub enum Engine {
    #[default]
    Whistle,
    Whisper(Arc<PathBuf>),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorkerOptions {
    pub use_gpu: bool,
}

impl Default for WorkerOptions {
    fn default() -> Self {
        Self { use_gpu: true }
    }
}

#[derive(Clone)]
pub struct TranscriptionWorker {
    inbox: Sender<Message>,
    shutting_down: Arc<AtomicBool>,
}

enum Message {
    Request(Request),
    Preload(Arc<PathBuf>),
    UnloadWhisper,
    AfterQueued(Box<dyn FnOnce() + Send>),
    Shutdown(Sender<()>),
}

#[derive(Debug, thiserror::Error)]
#[error("the transcription worker has stopped")]
pub struct WorkerStopped;

impl TranscriptionWorker {
    pub fn spawn<F, P>(model: PathBuf, on_result: F, on_preview: P) -> Result<Self, WhistleError>
    where
        F: FnMut(Job, Transcription) + Send + 'static,
        P: FnMut(Preview) + Send + 'static,
    {
        Self::spawn_with(model, WorkerOptions::default(), on_result, on_preview)
    }

    pub fn spawn_with<F, P>(
        model: PathBuf,
        options: WorkerOptions,
        on_result: F,
        on_preview: P,
    ) -> Result<Self, WhistleError>
    where
        F: FnMut(Job, Transcription) + Send + 'static,
        P: FnMut(Preview) + Send + 'static,
    {
        let (sender, inbox) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::channel();
        let shutting_down = Arc::new(AtomicBool::new(false));
        let flag = shutting_down.clone();
        thread::Builder::new()
            .name("transcription".into())
            .spawn(move || {
                let whistle = match load_whistle(&model) {
                    Ok(whistle) => whistle,
                    Err(error) => {
                        let _ = ready_tx.send(Err(error));
                        return;
                    }
                };
                let _ = ready_tx.send(Ok(()));
                WorkerThread {
                    engines: Engines::new(whistle, options),
                    inbox: Inbox::new(inbox),
                    shutting_down: flag,
                    on_result,
                    on_preview,
                }
                .run();
            })
            .map_err(WhistleError::Io)?;

        ready_rx
            .recv()
            .map_err(|_| WhistleError::Load("the transcription thread exited".into()))??;
        Ok(Self {
            inbox: sender,
            shutting_down,
        })
    }

    pub fn submit(&self, job: Job) -> Result<(), WorkerStopped> {
        self.send(Request::Segment(job))
    }

    pub fn send(&self, request: Request) -> Result<(), WorkerStopped> {
        self.inbox
            .send(Message::Request(request))
            .map_err(|_| WorkerStopped)
    }

    pub fn after_queued(&self, then: impl FnOnce() + Send + 'static) -> Result<(), WorkerStopped> {
        self.inbox
            .send(Message::AfterQueued(Box::new(then)))
            .map_err(|_| WorkerStopped)
    }

    pub fn preload(&self, engine: &Engine) {
        let message = match engine {
            Engine::Whisper(model) => Message::Preload(model.clone()),
            Engine::Whistle => Message::UnloadWhisper,
        };
        let _ = self.inbox.send(message);
    }

    pub fn shutdown(&self, timeout: Duration) {
        self.shutting_down.store(true, Ordering::Release);
        let (done, confirmed) = mpsc::channel();
        if self.inbox.send(Message::Shutdown(done)).is_err() {
            return;
        }
        if confirmed.recv_timeout(timeout).is_err() {
            log::warn!("the transcription worker didn't stop within {timeout:?}");
        }
    }
}

#[cfg(test)]
pub(crate) mod testing;
