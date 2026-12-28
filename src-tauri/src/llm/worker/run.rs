use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use super::summary_jobs::stopped_summary_job;
use super::{Active, Message, Running, Work, WorkerError, lock};
use crate::chat::job::{self as chat_job, ChatEvent, ChatJob};
use crate::llm::resident::Resident;
use crate::store::Store;
use crate::summarize::job::{self as summary_job, SummaryEvent, SummaryJob};

pub(super) struct Inbox<'a> {
    pub(super) messages: &'a Receiver<Message>,
    pub(super) closing: &'a AtomicBool,
}

pub(super) enum Stopped {
    Start(Box<SummaryJob>),
    Wait,
    Skip,
}

pub(super) fn start_stopped(
    store: &Store,
    finished: &Active,
    meeting_id: i64,
) -> Result<Stopped, WorkerError> {
    let mut active = lock(finished);
    match active.as_ref() {
        Some(running) if running.meeting_id == meeting_id && running.work == Work::Summary => {
            return Ok(Stopped::Skip);
        }
        Some(_) => return Ok(Stopped::Wait),
        None => {}
    }
    let Some(job) = stopped_summary_job(store, meeting_id)? else {
        return Ok(Stopped::Skip);
    };
    *active = Some(Running {
        meeting_id,
        work: Work::Summary,
        cancel: job.cancel.clone(),
    });
    Ok(Stopped::Start(Box::new(job)))
}

pub(super) fn run_worker(
    store: &Store,
    resident: Resident,
    idle_limit: Option<Duration>,
    inbox: Inbox,
    finished: &Active,
    on_summary: &dyn Fn(SummaryEvent),
    on_chat: &dyn Fn(ChatEvent),
) {
    WorkerThread {
        store,
        resident,
        idle_limit,
        inbox,
        finished,
        waiting: VecDeque::new(),
        on_summary,
        on_chat,
    }
    .run();
}

struct WorkerThread<'a> {
    store: &'a Store,
    resident: Resident,
    idle_limit: Option<Duration>,
    inbox: Inbox<'a>,
    finished: &'a Active,
    waiting: VecDeque<i64>,
    on_summary: &'a dyn Fn(SummaryEvent),
    on_chat: &'a dyn Fn(ChatEvent),
}

impl WorkerThread<'_> {
    fn run(mut self) {
        while let Some(message) = self.next_message() {
            match message {
                Message::Summary(job) => self.summarize(*job),
                Message::SummarizeStopped(meeting_id) => self.summarize_stopped(meeting_id),
                Message::Chat(job) => self.answer(*job),
                Message::IdleLimit(limit) => self.idle_limit = limit,
                Message::Unload => self.resident.unload(),
                Message::Shutdown(done) => {
                    self.resident.unload();
                    let _ = done.send(());
                    return;
                }
            }
        }
    }

    fn next_message(&mut self) -> Option<Message> {
        loop {
            if let Some(meeting_id) = self.next_waiting_meeting() {
                return Some(Message::SummarizeStopped(meeting_id));
            }
            let Some(limit) = self.idle_limit.filter(|_| self.resident.is_loaded()) else {
                return self.inbox.messages.recv().ok();
            };
            match self.inbox.messages.recv_timeout(limit) {
                Ok(message) => return Some(message),
                Err(RecvTimeoutError::Timeout) => self.resident.unload(),
                Err(RecvTimeoutError::Disconnected) => return None,
            }
        }
    }

    fn next_waiting_meeting(&mut self) -> Option<i64> {
        if lock(self.finished).is_some() {
            return None;
        }
        self.waiting.pop_front()
    }

    fn summarize(&mut self, job: SummaryJob) {
        let event = summary_job::run(self.store, &mut self.resident, job, self.on_summary);
        *lock(self.finished) = None;
        (self.on_summary)(event);
    }

    fn summarize_stopped(&mut self, meeting_id: i64) {
        if self.inbox.closing.load(Ordering::Acquire) {
            return;
        }
        match start_stopped(self.store, self.finished, meeting_id) {
            Ok(Stopped::Start(job)) => self.summarize(*job),
            Ok(Stopped::Wait) => self.waiting.push_back(meeting_id),
            Ok(Stopped::Skip) => {}
            Err(error) => (self.on_summary)(SummaryEvent::Failed {
                meeting_id,
                message: error.to_string(),
                cancelled: false,
            }),
        }
    }

    fn answer(&mut self, job: ChatJob) {
        let event = chat_job::run(self.store, &mut self.resident, job, self.on_chat);
        *lock(self.finished) = None;
        (self.on_chat)(event);
    }
}
