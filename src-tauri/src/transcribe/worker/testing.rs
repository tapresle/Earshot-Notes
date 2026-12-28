use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use super::{Job, Message, Request, TranscriptionWorker};

impl TranscriptionWorker {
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
}

pub(crate) struct Queue(mpsc::Receiver<Message>);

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
