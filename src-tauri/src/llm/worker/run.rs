use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use super::summary_jobs::stopped_summary_job;
use super::{Active, Message, Running, Work, WorkerError, lock};
use crate::chat::job::{self as chat_job, ChatEvent};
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
    mut resident: Resident,
    mut idle_limit: Option<Duration>,
    inbox: Inbox,
    finished: &Active,
    on_summary: &dyn Fn(SummaryEvent),
    on_chat: &dyn Fn(ChatEvent),
) {
    let mut waiting = VecDeque::new();
    loop {
        let next_waiting = if lock(finished).is_none() {
            waiting.pop_front()
        } else {
            None
        };
        let message = if let Some(meeting_id) = next_waiting {
            Message::SummarizeStopped(meeting_id)
        } else {
            match idle_limit.filter(|_| resident.is_loaded()) {
                Some(limit) => match inbox.messages.recv_timeout(limit) {
                    Ok(message) => message,
                    Err(RecvTimeoutError::Timeout) => {
                        resident.unload();
                        continue;
                    }
                    Err(RecvTimeoutError::Disconnected) => return,
                },
                None => match inbox.messages.recv() {
                    Ok(message) => message,
                    Err(_) => return,
                },
            }
        };
        match message {
            Message::Summary(job) => {
                let event = summary_job::run(store, &mut resident, *job, on_summary);
                *lock(finished) = None;
                on_summary(event);
            }
            Message::SummarizeStopped(meeting_id) => {
                if inbox.closing.load(Ordering::Acquire) {
                    continue;
                }
                match start_stopped(store, finished, meeting_id) {
                    Ok(Stopped::Start(job)) => {
                        let event = summary_job::run(store, &mut resident, *job, on_summary);
                        *lock(finished) = None;
                        on_summary(event);
                    }
                    Ok(Stopped::Wait) => waiting.push_back(meeting_id),
                    Ok(Stopped::Skip) => {}
                    Err(error) => on_summary(SummaryEvent::Failed {
                        meeting_id,
                        message: error.to_string(),
                        cancelled: false,
                    }),
                }
            }
            Message::Chat(job) => {
                let event = chat_job::run(store, &mut resident, *job, on_chat);
                *lock(finished) = None;
                on_chat(event);
            }
            Message::IdleLimit(limit) => idle_limit = limit,
            Message::Unload => resident.unload(),
            Message::Shutdown(done) => {
                resident.unload();
                let _ = done.send(());
                return;
            }
        }
    }
}
