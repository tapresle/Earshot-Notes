use super::*;
use crate::store::{ChatMessage, ChatRole, Summary};

fn summary() -> Summary {
    Summary {
        id: 1,
        meeting_id: 7,
        upto_ms: 60_000,
        is_final: true,
        body_markdown: "## Overview".to_owned(),
        model_id: "synthetic-model".to_owned(),
        created_at: 100,
        edited: false,
        can_restore: false,
    }
}

fn chat_message(role: ChatRole, text: &str) -> ChatMessage {
    ChatMessage {
        id: 1,
        meeting_id: 7,
        role,
        body_markdown: text.to_owned(),
        sources: Vec::new(),
        model_id: None,
        created_at: 100,
    }
}

#[test]
fn sends_each_summary_event_with_its_meeting() {
    let reading = Stage::Reading { part: 2, parts: 3 };
    for (event, message) in [
        (
            SummaryEvent::Progress {
                meeting_id: 7,
                stage: reading,
            },
            (
                "summary:progress",
                json!({ "meetingId": 7, "stage": "reading", "part": 2, "parts": 3 }),
            ),
        ),
        (
            SummaryEvent::Text {
                meeting_id: 7,
                text: "Hello".to_owned(),
            },
            ("summary:text", json!({ "meetingId": 7, "text": "Hello" })),
        ),
        (
            SummaryEvent::Done {
                meeting_id: 7,
                summary: summary(),
                title: Some("Launch".to_owned()),
            },
            (
                "summary:done",
                json!({ "meetingId": 7, "summary": summary(), "title": "Launch" }),
            ),
        ),
        (
            SummaryEvent::Failed {
                meeting_id: 7,
                message: "no memory".to_owned(),
                cancelled: false,
            },
            (
                "summary:failed",
                json!({ "meetingId": 7, "message": "no memory", "cancelled": false }),
            ),
        ),
    ] {
        assert_eq!(summary_payload(event), message);
    }
}

#[test]
fn sends_each_chat_event_with_its_meeting() {
    let question = chat_message(ChatRole::User, "When is the launch?");
    let answer = chat_message(ChatRole::Assistant, "On Friday.");
    for (event, message) in [
        (
            ChatEvent::Progress {
                meeting_id: 7,
                stage: Stage::Writing,
            },
            (
                "chat:progress",
                json!({ "meetingId": 7, "stage": "writing" }),
            ),
        ),
        (
            ChatEvent::Text {
                meeting_id: 7,
                text: "On".to_owned(),
            },
            ("chat:text", json!({ "meetingId": 7, "text": "On" })),
        ),
        (
            ChatEvent::Done {
                meeting_id: 7,
                question: question.clone(),
                answer: answer.clone(),
            },
            (
                "chat:done",
                json!({ "meetingId": 7, "question": question, "answer": answer }),
            ),
        ),
        (
            ChatEvent::Failed {
                meeting_id: 7,
                message: "stopped".to_owned(),
                cancelled: true,
            },
            (
                "chat:failed",
                json!({ "meetingId": 7, "message": "stopped", "cancelled": true }),
            ),
        ),
    ] {
        assert_eq!(chat_payload(event), message);
    }
}
