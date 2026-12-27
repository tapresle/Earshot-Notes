use std::sync::Arc;

use serde_json::json;
use tauri::{AppHandle, Emitter};

use crate::chat::job::ChatEvent;
use crate::events;
use crate::llm::generator::Generator;
use crate::llm::llama::LlamaGenerator;
use crate::llm::worker::ModelWorker;
use crate::models;
use crate::store::{self, Store};
use crate::summarize::job::SummaryEvent;

pub(crate) fn spawn_model_worker(app: &AppHandle, store: Arc<Store>) -> ModelWorker {
    let handle = app.clone();
    let load = Box::new(|model: &store::ModelRecord| {
        models::resolve_context_limit(std::path::Path::new(&model.file_path), &model.sha256)
            .and_then(|context_limit| {
                LlamaGenerator::load_with_context_limit(
                    std::path::Path::new(&model.file_path),
                    context_limit,
                )
            })
            .map(|generator| Box::new(generator) as Box<dyn Generator>)
    });
    let chat_handle = handle.clone();
    let on_summary = move |event: SummaryEvent| {
        let (name, payload) = match event {
            SummaryEvent::Progress { meeting_id, stage } => {
                let mut payload = serde_json::to_value(stage).unwrap_or_default();
                payload["meetingId"] = json!(meeting_id);
                (events::SUMMARY_PROGRESS, payload)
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
        };
        if let Err(error) = handle.emit(name, payload) {
            log::warn!("couldn't send {name} to the UI: {error}");
        }
    };
    let on_chat = move |event: ChatEvent| {
        let (name, payload) = match event {
            ChatEvent::Progress { meeting_id, stage } => {
                let mut payload = serde_json::to_value(stage).unwrap_or_default();
                payload["meetingId"] = json!(meeting_id);
                (events::CHAT_PROGRESS, payload)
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
        };
        if let Err(error) = chat_handle.emit(name, payload) {
            log::warn!("couldn't send {name} to the UI: {error}");
        }
    };
    ModelWorker::spawn(store, load, on_summary, on_chat)
}
