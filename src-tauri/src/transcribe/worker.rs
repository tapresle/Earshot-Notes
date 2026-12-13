use std::collections::VecDeque;
use std::ffi::CString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(test)]
use std::sync::mpsc::RecvTimeoutError;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use serde::Serialize;

use super::cleanup::clean;
use super::phantom::is_phantom;
use super::whisper::Whisper;
use super::whistle::{Transcription, Whistle, WhistleError};
use crate::chunker::Speech;
use crate::store::Source;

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

#[derive(Debug, Clone, PartialEq)]
pub struct LoadedModel {
    pub path: PathBuf,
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
    pub fn spawn<F, P>(
        candidates: Vec<PathBuf>,
        on_result: F,
        on_preview: P,
    ) -> Result<(Self, LoadedModel), WhistleError>
    where
        F: FnMut(Job, Transcription) + Send + 'static,
        P: FnMut(Preview) + Send + 'static,
    {
        Self::spawn_with(candidates, WorkerOptions::default(), on_result, on_preview)
    }

    pub fn spawn_with<F, P>(
        candidates: Vec<PathBuf>,
        options: WorkerOptions,
        mut on_result: F,
        mut on_preview: P,
    ) -> Result<(Self, LoadedModel), WhistleError>
    where
        F: FnMut(Job, Transcription) + Send + 'static,
        P: FnMut(Preview) + Send + 'static,
    {
        let (sender, inbox) = mpsc::channel::<Message>();
        let (ready_tx, ready_rx) = mpsc::channel();
        let flag = Arc::new(AtomicBool::new(false));
        let shutting_down = flag.clone();

        thread::Builder::new()
            .name("transcription".into())
            .spawn(move || {
                let whistle = match load_first(&candidates) {
                    Ok((whistle, path)) => {
                        let _ = ready_tx.send(Ok(LoadedModel { path }));
                        whistle
                    }
                    Err(error) => {
                        let _ = ready_tx.send(Err(error));
                        return;
                    }
                };
                let mut engines = Engines::new(whistle, options);
                let mut queue = Inbox::new(inbox);
                loop {
                    let request = match queue.next(&shutting_down) {
                        Next::Message(Message::Request(request)) => request,
                        Next::Message(Message::Preload(model)) => {
                            engines.failed = None;
                            engines.whisper(&model);
                            continue;
                        }
                        Next::Message(Message::UnloadWhisper) => {
                            engines.unload_whisper();
                            continue;
                        }
                        Next::Message(Message::AfterQueued(then)) => {
                            if !shutting_down.load(Ordering::Acquire) {
                                then();
                            }
                            continue;
                        }
                        Next::Message(Message::Shutdown(done)) => {
                            drop(engines);
                            drop(queue);
                            let _ = done.send(());
                            return;
                        }
                        Next::Preview(job, pending) => {
                            let preview = engines.preview(job);
                            pending.store(false, Ordering::Release);
                            if let Some(preview) = preview
                                && !queue.closes(preview.source)
                            {
                                on_preview(preview);
                            }
                            continue;
                        }
                        Next::Stopped => return,
                    };
                    if shutting_down.load(Ordering::Acquire) {
                        continue;
                    }
                    let mut job = match request {
                        Request::Segment(job) => job,
                        Request::ClearPreview {
                            meeting_id,
                            source,
                            start_ms,
                        } => {
                            on_preview(Preview {
                                meeting_id,
                                source,
                                start_ms,
                                text: String::new(),
                            });
                            continue;
                        }
                        Request::Preview { .. } => unreachable!("the inbox holds previews back"),
                    };
                    match engines.transcribe(&mut job).map(cleaned) {
                        Ok(t) if t.text.is_empty() => {}
                        Ok(t) if is_phantom(&t.text, job.speech) => log::debug!(
                            "dropped a likely phantom phrase for meeting {} at {} ms ({} ms of speech)",
                            job.meeting_id,
                            job.start_ms,
                            job.speech.ms
                        ),
                        Ok(t) => on_result(job, t),
                        Err(error) => log::warn!(
                            "transcription failed for meeting {} at {} ms: {error}",
                            job.meeting_id,
                            job.start_ms
                        ),
                    }
                }
            })
            .map_err(WhistleError::Io)?;

        let loaded = ready_rx
            .recv()
            .map_err(|_| WhistleError::Load("the transcription thread exited".into()))??;
        Ok((
            Self {
                inbox: sender,
                shutting_down: flag,
            },
            loaded,
        ))
    }

    #[cfg(test)]
    pub(crate) fn from_queue() -> (Self, Queue) {
        let (inbox, queue) = mpsc::channel();
        (
            Self {
                inbox,
                shutting_down: Arc::default(),
            },
            Queue(queue),
        )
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
pub(crate) struct Queue(mpsc::Receiver<Message>);

#[cfg(test)]
impl Queue {
    fn job(message: Message) -> Option<Job> {
        match message {
            Message::Request(Request::Segment(job)) => Some(job),
            Message::Request(_)
            | Message::Preload(_)
            | Message::UnloadWhisper
            | Message::AfterQueued(_)
            | Message::Shutdown(_) => None,
        }
    }

    pub fn recv_timeout(&self, timeout: Duration) -> Result<Job, RecvTimeoutError> {
        loop {
            if let Some(job) = Self::job(self.0.recv_timeout(timeout)?) {
                return Ok(job);
            }
        }
    }

    pub fn preload(&self, timeout: Duration) -> Option<Arc<PathBuf>> {
        match self.0.recv_timeout(timeout) {
            Ok(Message::Preload(model)) => Some(model),
            _ => None,
        }
    }

    pub fn try_iter(&self) -> impl Iterator<Item = Job> + '_ {
        self.0.try_iter().filter_map(Self::job)
    }
}

enum Next {
    Message(Message),
    Preview(Job, Arc<AtomicBool>),
    Stopped,
}

struct Inbox {
    receiver: Receiver<Message>,
    backlog: VecDeque<Message>,
    previews: VecDeque<(Job, Arc<AtomicBool>)>,
}

impl Inbox {
    fn new(receiver: Receiver<Message>) -> Self {
        Self {
            receiver,
            backlog: VecDeque::new(),
            previews: VecDeque::new(),
        }
    }

    fn next(&mut self, shutting_down: &AtomicBool) -> Next {
        loop {
            let message = match self.backlog.pop_front() {
                Some(message) => message,
                None => match self.receiver.try_recv() {
                    Ok(message) => message,
                    Err(mpsc::TryRecvError::Empty) => {
                        if let Some((job, pending)) = self.previews.pop_front() {
                            if shutting_down.load(Ordering::Acquire) {
                                pending.store(false, Ordering::Release);
                                continue;
                            }
                            return Next::Preview(job, pending);
                        }
                        match self.receiver.recv() {
                            Ok(message) => message,
                            Err(_) => return Next::Stopped,
                        }
                    }
                    Err(mpsc::TryRecvError::Disconnected) => return Next::Stopped,
                },
            };
            match message {
                Message::Request(Request::Preview { job, pending }) => {
                    self.drop_preview(job.source);
                    self.previews.push_back((job, pending));
                }
                Message::Request(request) => {
                    for source in [Source::Me, Source::Them] {
                        if request.closes(source) {
                            self.drop_preview(source);
                        }
                    }
                    return Next::Message(Message::Request(request));
                }
                other => return Next::Message(other),
            }
        }
    }

    fn closes(&mut self, source: Source) -> bool {
        self.backlog.extend(self.receiver.try_iter());
        self.backlog
            .iter()
            .any(|message| matches!(message, Message::Request(r) if r.closes(source)))
    }

    fn drop_preview(&mut self, source: Source) {
        self.previews.retain(|(job, pending)| {
            let keep = job.source != source;
            if !keep {
                pending.store(false, Ordering::Release);
            }
            keep
        });
    }
}

struct Engines {
    whistle: Whistle,
    whisper: Option<(Arc<PathBuf>, Whisper)>,
    failed: Option<Arc<PathBuf>>,
    options: WorkerOptions,
}

impl Engines {
    fn new(whistle: Whistle, options: WorkerOptions) -> Self {
        Self {
            whistle,
            whisper: None,
            failed: None,
            options,
        }
    }

    fn transcribe(&mut self, job: &mut Job) -> Result<Transcription, String> {
        let samples = std::mem::take(&mut job.samples);
        if let Engine::Whisper(model) = &job.engine {
            if let Some(whisper) = self.whisper(&model.clone()) {
                return whisper
                    .transcribe(&samples)
                    .map(|text| Transcription {
                        text,
                        language: Some("en".into()),
                        ttft_ms: 0.0,
                        decode_tps: 0.0,
                    })
                    .map_err(|error| error.to_string());
            }
            job.engine = Engine::Whistle;
        }
        self.whistle
            .transcribe_with_keywords(&samples, job.keywords.as_deref().map(CString::as_c_str))
            .map_err(|error| error.to_string())
    }

    fn preview(&mut self, mut job: Job) -> Option<Preview> {
        let text = match self.transcribe(&mut job).map(cleaned) {
            Ok(t) if is_phantom(&t.text, job.speech) => String::new(),
            Ok(t) => t.text,
            Err(error) => {
                log::debug!(
                    "a preview failed for meeting {} at {} ms: {error}",
                    job.meeting_id,
                    job.start_ms
                );
                return None;
            }
        };
        Some(Preview {
            meeting_id: job.meeting_id,
            source: job.source,
            start_ms: job.start_ms,
            text,
        })
    }

    fn whisper(&mut self, model: &Arc<PathBuf>) -> Option<&mut Whisper> {
        if self.failed.as_ref() == Some(model) {
            return None;
        }
        if self
            .whisper
            .as_ref()
            .is_some_and(|(loaded, _)| loaded == model)
        {
            return self.whisper.as_mut().map(|(_, whisper)| whisper);
        }
        self.whisper = None;
        match Whisper::load(model, self.options.use_gpu) {
            Ok(whisper) => {
                log::info!("loaded Whisper from {}", model.display());
                self.whisper = Some((model.clone(), whisper));
                self.whisper.as_mut().map(|(_, whisper)| whisper)
            }
            Err(error) => {
                log::error!("transcribing with Whistle instead of Whisper: {error}");
                self.failed = Some(model.clone());
                None
            }
        }
    }

    fn unload_whisper(&mut self) {
        self.failed = None;
        if self.whisper.take().is_some() {
            log::info!("unloaded Whisper");
        }
    }
}

fn cleaned(transcription: Transcription) -> Transcription {
    Transcription {
        text: clean(&transcription.text),
        ..transcription
    }
}

pub fn load_first(candidates: &[PathBuf]) -> Result<(Whistle, PathBuf), WhistleError> {
    let mut last_error = None;
    for path in candidates.iter().filter(|p| Path::exists(p)) {
        match Whistle::load(path) {
            Ok(whistle) => return Ok((whistle, path.clone())),
            Err(error) => {
                log::warn!("couldn't load Whistle from {}: {error}", path.display());
                last_error = Some(error);
            }
        }
    }
    Err(last_error.unwrap_or_else(|| {
        WhistleError::Load(format!(
            "no Whistle model found (looked in {})",
            candidates
                .iter()
                .map(|p| p.display().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        ))
    }))
}
