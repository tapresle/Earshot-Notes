use std::path::Path;
use std::sync::Arc;

use serde_json::{Value, json};
use tauri::{AppHandle, Emitter};

use crate::chat::job::ChatEvent;
use crate::events;
use crate::llm::generator::{GenerateError, Generator};
use crate::llm::llama::LlamaGenerator;
use crate::llm::worker::{ModelWorker, Stage};
use crate::models;
use crate::store::{self, Store};
use crate::summarize::job::SummaryEvent;

pub(crate) fn spawn_model_worker(app: &AppHandle, store: Arc<Store>) -> ModelWorker {
    let summary_window = app.clone();
    let chat_window = app.clone();
    ModelWorker::spawn(
        store,
        Box::new(load_model),
        move |event| send(&summary_window, summary_payload(event)),
        move |event| send(&chat_window, chat_payload(event)),
    )
}

fn load_model(model: &store::ModelRecord) -> Result<Box<dyn Generator>, GenerateError> {
    let path = Path::new(&model.file_path);
    let context_limit = models::resolve_context_limit(path, &model.sha256)?;
    let generator = LlamaGenerator::load_with_context_limit(path, context_limit)?;
    Ok(Box::new(generator))
}

fn send(app: &AppHandle, (name, payload): (&str, Value)) {
    if let Err(error) = app.emit(name, payload) {
        log::warn!("couldn't send {name} to the UI: {error}");
    }
}

fn summary_payload(event: SummaryEvent) -> (&'static str, Value) {
    match event {
        SummaryEvent::Progress { meeting_id, stage } => {
            (events::SUMMARY_PROGRESS, progress(meeting_id, stage))
        }
        SummaryEvent::Text { meeting_id, text } => (
            events::SUMMARY_TEXT,
            json!({ "meetingId": meeting_id, "text": text }),
        ),
        SummaryEvent::Done {
            meeting_id,
            summary,
            title,
        } => (
            events::SUMMARY_DONE,
            json!({ "meetingId": meeting_id, "summary": summary, "title": title }),
        ),
        SummaryEvent::Failed {
            meeting_id,
            message,
            cancelled,
        } => (
            events::SUMMARY_FAILED,
            json!({ "meetingId": meeting_id, "message": message, "cancelled": cancelled }),
        ),
    }
}

fn chat_payload(event: ChatEvent) -> (&'static str, Value) {
    match event {
        ChatEvent::Progress { meeting_id, stage } => {
            (events::CHAT_PROGRESS, progress(meeting_id, stage))
        }
        ChatEvent::Text { meeting_id, text } => (
            events::CHAT_TEXT,
            json!({ "meetingId": meeting_id, "text": text }),
        ),
        ChatEvent::Done {
            meeting_id,
            question,
            answer,
        } => (
            events::CHAT_DONE,
            json!({ "meetingId": meeting_id, "question": question, "answer": answer }),
        ),
        ChatEvent::Failed {
            meeting_id,
            message,
            cancelled,
        } => (
            events::CHAT_FAILED,
            json!({ "meetingId": meeting_id, "message": message, "cancelled": cancelled }),
        ),
    }
}

fn progress(meeting_id: i64, stage: Stage) -> Value {
    let mut payload = serde_json::to_value(stage).unwrap_or_default();
    payload["meetingId"] = json!(meeting_id);
    payload
}

#[cfg(test)]
mod tests;
