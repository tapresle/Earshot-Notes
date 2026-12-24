use super::*;
use crate::store::Source;

fn line(start_ms: i64, end_ms: i64) -> TranscriptSegment {
    TranscriptSegment {
        id: start_ms,
        meeting_id: 1,
        source: Source::Them,
        start_ms,
        end_ms,
        text: "word".into(),
        language: None,
        speaker: None,
        edited: false,
    }
}

#[test]
fn orders_marked_lines_by_how_close_they_are_to_a_click() {
    let segments = [
        line(0, 4_000),
        line(35_000, 39_000),
        line(50_000, 54_000),
        line(58_000, 70_000),
        line(90_000, 94_000),
        line(190_000, 199_000),
    ];
    let marks = [Mark::at(1, 60_000), Mark::at(2, 200_000)];

    assert_eq!(closest_to_clicks(&segments, &marks), [3, 5, 2, 1]);
}

#[test]
fn finds_no_marked_lines_when_a_mark_is_on_silence() {
    let segments = [line(0, 4_000), line(90_000, 94_000)];

    assert!(closest_to_clicks(&segments, &[Mark::at(1, 60_000)]).is_empty());
}

#[test]
fn adds_the_rule_to_the_system_message_and_leaves_the_rest() {
    let messages = with_rule(vec![Message::system("Rules:"), Message::user("Meeting")]);

    assert_eq!(messages[0].content, format!("Rules:\n{MARKED_RULE}"));
    assert_eq!(messages[1].content, "Meeting");
}

#[test]
fn adds_the_marked_lines_word_for_word_after_the_transcript() {
    let messages = with_marked_lines(
        vec![Message::system("Rules:"), Message::user("Transcript")],
        &[
            labeled("[0:12] Ava: Ship it."),
            labeled("[0:20] Me: Agreed."),
        ],
    );

    let user = &messages[1].content;
    assert!(user.starts_with("Transcript\n\n"), "{user}");
    assert!(
        user.contains("[IMPORTANT] [0:12] Ava: Ship it.\n[IMPORTANT] [0:20] Me: Agreed."),
        "{user}"
    );
    assert!(messages[0].content.ends_with(MARKED_RULE));
}
