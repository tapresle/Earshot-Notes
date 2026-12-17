use super::*;

#[test]
fn sends_the_summary_instructions_in_the_shape_the_ui_reads() {
    let value = serde_json::to_value(SummaryInstructions::with(Some("Mine.".into()))).unwrap();

    assert_eq!(value["default"], DEFAULT_INSTRUCTIONS);
    assert_eq!(value["rules"], READING_RULES);
    assert_eq!(value["custom"], "Mine.");
    assert_eq!(value["maxChars"], 6000);
    assert_eq!(
        serde_json::to_value(SummaryInstructions::with(None)).unwrap()["custom"],
        serde_json::Value::Null
    );
}

#[test]
fn refuses_long_summary_instructions_as_invalid_input() {
    let error = CommandError::from(instructions::SaveError::TooLong);

    assert_eq!(error.kind, ErrorKind::Invalid);
    assert_eq!(
        error.message,
        "summary instructions can be at most 6,000 characters"
    );
}
