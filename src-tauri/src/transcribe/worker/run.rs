use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::engines::{Engines, cleaned};
use super::inbox::{Inbox, Next};
use super::{Job, Message, Preview, Request};
use crate::transcribe::phantom::is_phantom;
use crate::transcribe::whistle::Transcription;

pub(super) struct WorkerThread<F, P> {
    pub(super) engines: Engines,
    pub(super) inbox: Inbox,
    pub(super) shutting_down: Arc<AtomicBool>,
    pub(super) on_result: F,
    pub(super) on_preview: P,
}

impl<F, P> WorkerThread<F, P>
where
    F: FnMut(Job, Transcription),
    P: FnMut(Preview),
{
    pub(super) fn run(mut self) {
        loop {
            match self.inbox.next(&self.shutting_down) {
                Next::Message(Message::Request(request)) => {
                    if !self.is_shutting_down() {
                        self.handle(request);
                    }
                }
                Next::Message(Message::Preload(model)) => self.engines.preload_whisper(&model),
                Next::Message(Message::UnloadWhisper) => self.engines.unload_whisper(),
                Next::Message(Message::AfterQueued(then)) => {
                    if !self.is_shutting_down() {
                        then();
                    }
                }
                Next::Message(Message::Shutdown(done)) => {
                    drop(self.engines);
                    drop(self.inbox);
                    let _ = done.send(());
                    return;
                }
                Next::Preview(job, pending) => self.preview(job, &pending),
                Next::Stopped => return,
            }
        }
    }

    fn is_shutting_down(&self) -> bool {
        self.shutting_down.load(Ordering::Acquire)
    }

    fn handle(&mut self, request: Request) {
        match request {
            Request::Segment(job) => self.transcribe(job),
            Request::ClearPreview {
                meeting_id,
                source,
                start_ms,
            } => (self.on_preview)(Preview {
                meeting_id,
                source,
                start_ms,
                text: String::new(),
            }),
            Request::Preview { .. } => unreachable!("the inbox holds previews back"),
        }
    }

    fn preview(&mut self, job: Job, pending: &AtomicBool) {
        let preview = self.engines.preview(job);
        pending.store(false, Ordering::Release);
        if let Some(preview) = preview
            && !self.inbox.closes(preview.source)
        {
            (self.on_preview)(preview);
        }
    }

    fn transcribe(&mut self, mut job: Job) {
        match self.engines.transcribe(&mut job).map(cleaned) {
            Ok(t) if t.text.is_empty() => {}
            Ok(t) if is_phantom(&t.text, job.speech) => log::debug!(
                "dropped a likely phantom phrase for meeting {} at {} ms ({} ms of speech)",
                job.meeting_id,
                job.start_ms,
                job.speech.ms
            ),
            Ok(t) => (self.on_result)(job, t),
            Err(error) => log::warn!(
                "transcription failed for meeting {} at {} ms: {error}",
                job.meeting_id,
                job.start_ms
            ),
        }
    }
}
