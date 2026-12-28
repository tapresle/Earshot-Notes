use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};

use super::{Job, Message, Request};
use crate::store::Source;

pub(super) enum Next {
    Message(Message),
    Preview(Job, Arc<AtomicBool>),
    Stopped,
}

pub(super) struct Inbox {
    receiver: Receiver<Message>,
    backlog: VecDeque<Message>,
    previews: VecDeque<(Job, Arc<AtomicBool>)>,
}

impl Inbox {
    pub(super) fn new(receiver: Receiver<Message>) -> Self {
        Self {
            receiver,
            backlog: VecDeque::new(),
            previews: VecDeque::new(),
        }
    }

    pub(super) fn next(&mut self, shutting_down: &AtomicBool) -> Next {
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

    pub(super) fn closes(&mut self, source: Source) -> bool {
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

#[cfg(test)]
mod tests;
