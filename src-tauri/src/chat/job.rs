use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::answer::{Ask, answer};
use crate::llm::generator::GenerateError;
use crate::llm::resident::Resident;
use crate::llm::worker::Stage;
use crate::store::{ChatMessage, ModelRecord, NewExchange, Store, StoreError, TranscriptSegment};

pub const MAX_QUESTION_CHARS: usize = 2000;

#[derive(Debug, Clone, PartialEq)]
pub enum ChatEvent {
    Progress {
        meeting_id: i64,
        stage: Stage,
    },
    Text {
        meeting_id: i64,
        text: String,
    },
    Done {
        meeting_id: i64,
        question: ChatMessage,
        answer: ChatMessage,
    },
    Failed {
        meeting_id: i64,
        message: String,
        cancelled: bool,
    },
}

pub struct ChatJob {
    pub meeting_id: i64,
    pub model: ModelRecord,
    pub title: String,
    pub notes_markdown: String,
    pub segments: Vec<TranscriptSegment>,
    pub terms: Vec<String>,
    pub history: Vec<ChatMessage>,
    pub question: String,
    pub cancel: Arc<AtomicBool>,
}

#[derive(Debug, thiserror::Error)]
enum JobError {
    #[error(transparent)]
    Answer(#[from] GenerateError),
    #[error("couldn't save the answer: {0}")]
    Store(#[from] StoreError),
}

pub fn run(
    store: &Store,
    resident: &mut Resident,
    job: ChatJob,
    on_event: &dyn Fn(ChatEvent),
) -> ChatEvent {
    let meeting_id = job.meeting_id;
    match answer_and_save(store, resident, job, on_event) {
        Ok((question, answer)) => ChatEvent::Done {
            meeting_id,
            question,
            answer,
        },
        Err(error) => ChatEvent::Failed {
            meeting_id,
            cancelled: matches!(error, JobError::Answer(GenerateError::Cancelled)),
            message: error.to_string(),
        },
    }
}

fn answer_and_save(
    store: &Store,
    resident: &mut Resident,
    job: ChatJob,
    on_event: &dyn Fn(ChatEvent),
) -> Result<(ChatMessage, ChatMessage), JobError> {
    let meeting_id = job.meeting_id;
    let cancelled = || job.cancel.load(Ordering::Relaxed);
    if cancelled() {
        return Err(GenerateError::Cancelled.into());
    }
    let generator = resident.get(&job.model, || {
        on_event(ChatEvent::Progress {
            meeting_id,
            stage: Stage::Loading,
        })
    })?;
    if cancelled() {
        return Err(GenerateError::Cancelled.into());
    }
    on_event(ChatEvent::Progress {
        meeting_id,
        stage: Stage::Writing,
    });
    let ask = Ask {
        title: &job.title,
        notes_markdown: &job.notes_markdown,
        segments: &job.segments,
        terms: &job.terms,
        history: &job.history,
        question: &job.question,
    };
    let answer = answer(generator, &ask, &job.cancel, &mut |text| {
        on_event(ChatEvent::Text {
            meeting_id,
            text: text.to_owned(),
        })
    })?;
    Ok(store.insert_chat_exchange(NewExchange {
        meeting_id,
        question: job.question,
        answer_markdown: answer.markdown,
        sources: answer.sources,
        model_id: job.model.id,
    })?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_the_question_length_the_window_allows() {
        let window: serde_json::Value = serde_json::from_str(include_str!(
            "../../tests/fixtures/shared/chat-question.json"
        ))
        .unwrap();

        assert_eq!(window["maxChars"], MAX_QUESTION_CHARS);
    }
}
