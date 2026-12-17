use super::*;

fn exchange(meeting_id: i64, question: &str) -> NewExchange {
    NewExchange {
        meeting_id,
        question: question.into(),
        answer_markdown: "It moved to May 4 [S1].".into(),
        sources: vec![
            Citation::Transcript {
                label: "S1".into(),
                segment_id: 7,
                start_ms: 65_000,
            },
            Citation::Notes {
                label: "N1".into(),
                text: "- launch: May 4".into(),
            },
        ],
        model_id: "test-model".into(),
    }
}

#[test]
fn saves_a_question_and_answer_and_reads_them_back_in_order() {
    let store = Store::open_in_memory().unwrap();
    let id = store.create_meeting("Sync").unwrap().id;

    let (question, answer) = store
        .insert_chat_exchange(exchange(id, "When is the launch?"))
        .unwrap();
    store
        .insert_chat_exchange(exchange(id, "Who owns it?"))
        .unwrap();

    assert_eq!(question.role, ChatRole::User);
    assert_eq!(question.model_id, None);
    assert_eq!(answer.role, ChatRole::Assistant);
    assert_eq!(answer.sources.len(), 2);
    let saved = store.chat_messages(id).unwrap();
    assert_eq!(saved.len(), 4);
    assert_eq!(saved[0], question);
    assert_eq!(saved[1], answer);
    assert_eq!(saved[2].body_markdown, "Who owns it?");
}

#[test]
fn keeps_each_meeting_s_chat_separate() {
    let store = Store::open_in_memory().unwrap();
    let a = store.create_meeting("A").unwrap().id;
    let b = store.create_meeting("B").unwrap().id;

    store.insert_chat_exchange(exchange(a, "Question")).unwrap();

    assert_eq!(store.chat_messages(a).unwrap().len(), 2);
    assert!(store.chat_messages(b).unwrap().is_empty());
}

#[test]
fn deletes_the_chat_with_its_meeting() {
    let store = Store::open_in_memory().unwrap();
    let id = store.create_meeting("Sync").unwrap().id;
    store
        .insert_chat_exchange(exchange(id, "Question"))
        .unwrap();

    store.delete_meeting(id).unwrap();

    assert!(store.chat_messages(id).unwrap().is_empty());
    let rows: i64 = store
        .conn()
        .query_row("SELECT COUNT(*) FROM chat_messages", [], |row| row.get(0))
        .unwrap();
    assert_eq!(rows, 0);
}

#[test]
fn refuses_an_exchange_for_a_deleted_meeting() {
    let store = Store::open_in_memory().unwrap();

    assert!(matches!(
        store.insert_chat_exchange(exchange(42, "Question")),
        Err(StoreError::MeetingNotFound(42))
    ));
    assert!(store.chat_messages(42).unwrap().is_empty());
}

#[test]
fn serializes_citations_for_the_ui() {
    let transcript = Citation::Transcript {
        label: "S1".into(),
        segment_id: 7,
        start_ms: 65_000,
    };

    assert_eq!(
        serde_json::to_value(&transcript).unwrap(),
        serde_json::json!({ "kind": "transcript", "label": "S1", "segmentId": 7, "startMs": 65000 })
    );
    assert_eq!(transcript.label(), "S1");
}
