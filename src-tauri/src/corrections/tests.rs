use super::*;
use crate::store::{NewSegment, Source};

fn store_with(text: &str) -> (Store, i64) {
    let store = Store::open_in_memory().unwrap();
    store.create_meeting("Sync").unwrap();
    let id = add_line(&store, 1, 0, text);
    (store, id)
}

fn add_line(store: &Store, meeting_id: i64, start_ms: i64, text: &str) -> i64 {
    store
        .insert_transcribed_segment(NewSegment {
            meeting_id,
            source: Source::Them,
            start_ms,
            end_ms: start_ms + 1_000,
            text: text.into(),
            language: Some("en".into()),
            speaker: None,
        })
        .unwrap()
        .segment
        .unwrap()
        .id
}

#[test]
fn an_edit_becomes_one_trimmed_line() {
    let (store, id) = store_with("Ask cora vina today.");

    let line = edit_line(&store, id, "  Ask Corvina\n today.  ").unwrap();

    assert_eq!(line.text, "Ask Corvina today.");
}

#[test]
fn an_empty_edit_is_refused_and_the_line_stays() {
    let (store, id) = store_with("Ask cora vina today.");

    for empty in ["", " \n\t "] {
        let error = edit_line(&store, id, empty).unwrap_err();
        assert!(matches!(error, CorrectionError::Empty));
    }

    assert_eq!(
        store.list_segments(1).unwrap()[0].text,
        "Ask cora vina today."
    );
}

#[test]
fn an_edit_has_a_length_limit() {
    let (store, id) = store_with("Hello.");

    assert!(edit_line(&store, id, &"é".repeat(MAX_LINE_CHARS)).is_ok());
    let error = edit_line(&store, id, &"é".repeat(MAX_LINE_CHARS + 1)).unwrap_err();

    assert!(matches!(error, CorrectionError::TooLong));
}

#[test]
fn the_window_and_the_core_share_the_length_limit() {
    let window: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/shared/transcript-line.json"
    ))
    .unwrap();

    assert_eq!(window["maxChars"], MAX_LINE_CHARS);
}
