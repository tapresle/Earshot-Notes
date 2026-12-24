mod run;
mod summary_jobs;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use serde::Serialize;

use super::resident::{KeepLoaded, ModelLoader, Resident};
use crate::chat::job::{ChatEvent, ChatJob, MAX_QUESTION_CHARS};
use crate::store::settings::KEEP_MODEL_LOADED;
use crate::store::{Store, StoreError};
use crate::summarize::job::{SummaryEvent, SummaryJob};
use run::{Inbox, run_worker};
use summary_jobs::{summary_job, terms};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", tag = "stage")]
pub enum Stage {
    Loading,
    Reading { part: usize, parts: usize },
    Writing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Work {
    Summary,
    Chat,
}

#[derive(Debug, thiserror::Error)]
pub enum WorkerError {
    #[error("{}", match .0 {
        Work::Summary => "a summary is being written; wait for it to finish or cancel it",
        Work::Chat => "an answer is being written; wait for it to finish or cancel it",
    })]
    Busy(Work),
    #[error("type a question first")]
    EmptyQuestion,
    #[error("questions can be at most {MAX_QUESTION_CHARS} characters")]
    QuestionTooLong,
    #[error("there's nothing to ask about yet. Record the meeting or write some notes first")]
    NothingToAsk,
    #[error("add a local AI model first")]
    NoModel,
    #[error("there's nothing to summarize yet. Record the meeting or write some notes first")]
    NothingToSummarize,
    #[error("the summarizer stopped unexpectedly; restart the app to summarize again")]
    Stopped,
    #[error(transparent)]
    Store(#[from] StoreError),
}

struct Running {
    meeting_id: i64,
    work: Work,
    cancel: Arc<AtomicBool>,
}

type Active = Arc<Mutex<Option<Running>>>;

enum Message {
    Summary(Box<SummaryJob>),
    SummarizeStopped(i64),
    Chat(Box<ChatJob>),
    IdleLimit(Option<Duration>),
    Unload,
    Shutdown(Sender<()>),
}

pub struct ModelWorker {
    inbox: Sender<Message>,
    active: Active,
    closing: Arc<AtomicBool>,
}

impl ModelWorker {
    pub fn spawn(
        store: Arc<Store>,
        load: ModelLoader,
        on_event: impl Fn(SummaryEvent) + Send + 'static,
        on_chat: impl Fn(ChatEvent) + Send + 'static,
    ) -> Self {
        let keep = store.setting(KEEP_MODEL_LOADED).unwrap_or_else(|error| {
            log::warn!("couldn't read how long to keep the model loaded: {error}");
            None
        });
        let idle_limit = KeepLoaded::from_setting(keep.as_deref()).idle_limit();
        let (inbox, messages) = mpsc::channel();
        let active: Active = Arc::default();
        let finished = active.clone();
        let closing = Arc::new(AtomicBool::new(false));
        let quitting = closing.clone();
        thread::Builder::new()
            .name("model-worker".into())
            .spawn(move || {
                run_worker(
                    &store,
                    Resident::new(load),
                    idle_limit,
                    Inbox {
                        messages: &messages,
                        closing: &quitting,
                    },
                    &finished,
                    &on_event,
                    &on_chat,
                )
            })
            .expect("couldn't start the worker thread");
        Self {
            inbox,
            active,
            closing,
        }
    }

    pub fn keep_loaded(&self, keep: KeepLoaded) {
        self.set_idle_limit(keep.idle_limit());
    }

    fn set_idle_limit(&self, limit: Option<Duration>) {
        let _ = self.inbox.send(Message::IdleLimit(limit));
    }

    pub fn unload(&self) {
        let _ = self.inbox.send(Message::Unload);
    }

    pub fn shutdown(&self, timeout: Duration) {
        self.closing.store(true, Ordering::Release);
        if let Some(running) = lock(&self.active).as_ref() {
            running.cancel.store(true, Ordering::Relaxed);
        }
        let (done, confirmed) = mpsc::channel();
        if self.inbox.send(Message::Shutdown(done)).is_err() {
            return;
        }
        if confirmed.recv_timeout(timeout).is_err() {
            log::warn!("the model worker didn't stop within {timeout:?}");
        }
    }

    pub fn summarize(
        &self,
        store: &Store,
        meeting_id: i64,
        is_final: bool,
    ) -> Result<(), WorkerError> {
        let mut active = lock(&self.active);
        refuse_if_busy(&active)?;
        let job = summary_job(store, meeting_id, is_final)?;
        let running = Running {
            meeting_id,
            work: Work::Summary,
            cancel: job.cancel.clone(),
        };
        self.inbox
            .send(Message::Summary(Box::new(job)))
            .map_err(|_| WorkerError::Stopped)?;
        *active = Some(running);
        Ok(())
    }

    pub fn summarize_stopped(&self, meeting_id: i64) {
        if self
            .inbox
            .send(Message::SummarizeStopped(meeting_id))
            .is_err()
        {
            log::warn!("couldn't summarize meeting {meeting_id}: the model worker has stopped");
        }
    }

    pub fn ask(&self, store: &Store, meeting_id: i64, question: &str) -> Result<(), WorkerError> {
        let question = question.trim();
        if question.is_empty() {
            return Err(WorkerError::EmptyQuestion);
        }
        if question.chars().count() > MAX_QUESTION_CHARS {
            return Err(WorkerError::QuestionTooLong);
        }
        let mut active = lock(&self.active);
        refuse_if_busy(&active)?;
        let model = store.selected_model()?.ok_or(WorkerError::NoModel)?;
        let detail = store.get_meeting(meeting_id)?;
        let segments = store.list_segments(meeting_id)?;
        if segments.is_empty() && detail.notes_markdown.trim().is_empty() {
            return Err(WorkerError::NothingToAsk);
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let job = ChatJob {
            meeting_id,
            model,
            title: detail.meeting.title,
            notes_markdown: detail.notes_markdown,
            segments,
            terms: terms(store)?,
            history: store.chat_messages(meeting_id)?,
            question: question.to_owned(),
            cancel: cancel.clone(),
        };
        self.inbox
            .send(Message::Chat(Box::new(job)))
            .map_err(|_| WorkerError::Stopped)?;
        *active = Some(Running {
            meeting_id,
            work: Work::Chat,
            cancel,
        });
        Ok(())
    }

    pub fn cancel_summary(&self) -> bool {
        self.cancel_if(|running| running.work == Work::Summary)
    }

    pub fn cancel_chat(&self) -> bool {
        self.cancel_if(|running| running.work == Work::Chat)
    }

    pub fn cancel_meeting(&self, meeting_id: i64) -> bool {
        self.cancel_if(|running| running.meeting_id == meeting_id)
    }

    fn cancel_if(&self, matches: impl FnOnce(&Running) -> bool) -> bool {
        match lock(&self.active).as_ref() {
            Some(running) if matches(running) => {
                running.cancel.store(true, Ordering::Relaxed);
                true
            }
            _ => false,
        }
    }

    pub fn when_idle<T>(&self, f: impl FnOnce() -> T) -> Result<T, WorkerError> {
        let active = lock(&self.active);
        refuse_if_busy(&active)?;
        Ok(f())
    }

    pub fn unless_summarizing<T>(
        &self,
        meeting_id: i64,
        f: impl FnOnce() -> T,
    ) -> Result<T, WorkerError> {
        let active = lock(&self.active);
        match active.as_ref() {
            Some(running) if running.meeting_id == meeting_id && running.work == Work::Summary => {
                Err(WorkerError::Busy(Work::Summary))
            }
            _ => Ok(f()),
        }
    }

    pub fn active_summary(&self) -> Option<i64> {
        self.active_for(Work::Summary)
    }

    pub fn active_chat(&self) -> Option<i64> {
        self.active_for(Work::Chat)
    }

    fn active_for(&self, work: Work) -> Option<i64> {
        lock(&self.active)
            .as_ref()
            .filter(|running| running.work == work)
            .map(|running| running.meeting_id)
    }
}

fn lock(active: &Active) -> MutexGuard<'_, Option<Running>> {
    active.lock().unwrap_or_else(|e| e.into_inner())
}

fn refuse_if_busy(active: &Option<Running>) -> Result<(), WorkerError> {
    match active {
        Some(running) => Err(WorkerError::Busy(running.work)),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests;
