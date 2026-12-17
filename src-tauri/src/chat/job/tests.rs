use super::*;

#[test]
fn accepts_the_question_length_the_window_allows() {
    let window: serde_json::Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/shared/chat-question.json"
    ))
    .unwrap();

    assert_eq!(window["maxChars"], MAX_QUESTION_CHARS);
}
