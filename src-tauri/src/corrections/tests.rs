use super::*;
use crate::store::{NewSegment, Source};
use crate::vocabulary::{MAX_TERMS, Term, Vocabulary};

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

    assert_eq!(line.line.text, "Ask Corvina today.");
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

#[test]
fn a_short_fix_offers_a_vocabulary_entry_with_its_effect() {
    let (store, id) = store_with("Ask cora vina today.");
    store.create_meeting("Retro").unwrap();
    add_line(&store, 1, 5_000, "Then cora vina calls.");
    add_line(&store, 2, 0, "Did cora vina answer?");

    let edited = edit_line(&store, id, "Ask Corvina today.").unwrap();

    assert_eq!(
        serde_json::to_value(edited.offer).unwrap(),
        serde_json::json!({
            "kind": "learn",
            "term": "Corvina",
            "heardAs": "cora vina",
            "lines": 2,
            "meetings": 2,
        })
    );
    assert!(store.vocabulary().unwrap().is_empty());
    assert_eq!(
        store.list_segments(2).unwrap()[0].text,
        "Did cora vina answer?"
    );
}

#[test]
fn a_rewrite_offers_nothing() {
    let (store, id) = store_with("Ask cora vina today.");

    let edited = edit_line(&store, id, "Somebody has to call her before we leave.").unwrap();

    assert_eq!(edited.offer, None);
}

#[test]
fn a_changed_whole_line_is_saved_without_an_offer() {
    let (store, id) = store_with("Sounds good.");

    let edited = edit_line(&store, id, "That works.").unwrap();

    assert_eq!(edited.offer, None);
    assert_eq!(edited.line.text, "That works.");
    assert_eq!(store.list_segments(1).unwrap(), [edited.line]);
}

#[test]
fn a_full_vocabulary_says_why_and_keeps_the_edit() {
    let (store, id) = store_with("Ask cora vina today.");
    let terms = (0..MAX_TERMS)
        .map(|i| Term {
            term: format!("Term {i}"),
            heard_as: Vec::new(),
        })
        .collect();
    store
        .set_vocabulary(&Vocabulary::new(terms).unwrap())
        .unwrap();

    let edited = edit_line(&store, id, "Ask Corvina today.").unwrap();

    assert_eq!(edited.line.text, "Ask Corvina today.");
    assert_eq!(
        serde_json::to_value(edited.offer).unwrap(),
        serde_json::json!({
            "kind": "blocked",
            "term": "Corvina",
            "heardAs": "cora vina",
            "reason": "the vocabulary can have at most 200 terms",
        })
    );
}
