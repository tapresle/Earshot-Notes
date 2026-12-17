use super::*;

#[test]
fn recognizes_a_participant_line_heard_again() {
    assert!(is_echo(
        "I'll send the final strings tonight.",
        &["Agreed, I'll send the final strings tonight."]
    ));
}

#[test]
fn allows_for_words_heard_differently() {
    assert!(is_echo(
        "we moved the invoices over to the ledger yesterday",
        &["We moved the quarterly invoices over to the new ledger yesterday."]
    ));
}

#[test]
fn spans_participant_segments_split_at_different_pauses() {
    assert!(is_echo(
        "the grouped one tested better people found the model sizes faster",
        &[
            "The grouped one tested better.",
            "People found the model sizes faster.",
        ]
    ));
}

#[test]
fn keeps_what_you_said_yourself() {
    assert!(!is_echo(
        "Can you have that done by Thursday?",
        &["I have one more pass on the second screen, then it's final."]
    ));
}

#[test]
fn keeps_your_words_said_over_the_echo() {
    assert!(!is_echo(
        "wait before that can we talk about the budget for the move",
        &["the budget is fine"]
    ));
}

#[test]
fn keeps_short_replies_and_needs_participants() {
    assert!(!is_echo("Yeah, okay.", &["Yeah, okay."]));
    assert!(!is_echo("I'll send the final strings tonight.", &[]));
}

#[test]
fn removes_echo_from_a_segment_that_mixes_it_with_your_words() {
    assert_eq!(
        without_echo(
            "we moved the invoices over to the ledger yesterday, okay, can you send me the totals",
            &["We moved the invoices over to the new ledger yesterday."]
        )
        .as_deref(),
        Some("okay, can you send me the totals")
    );
}

#[test]
fn removes_echo_in_the_middle_and_allows_words_heard_differently() {
    assert_eq!(
        without_echo(
            "right, the grouped one tested batter with people, so let's ship it",
            &["The grouped one tested better with people."]
        )
        .as_deref(),
        Some("right, so let's ship it")
    );
}

#[test]
fn leaves_short_shared_phrases_alone() {
    assert_eq!(
        without_echo(
            "I'll send the report after lunch",
            &["Did you send the report yet?"]
        ),
        None
    );
}

#[test]
fn finds_nothing_without_a_repeat() {
    assert_eq!(
        without_echo(
            "Can you have that done by Thursday?",
            &["The budget is fine."]
        ),
        None
    );
    assert_eq!(
        without_echo("Can you have that done by Thursday?", &[]),
        None
    );
}

#[test]
fn ignores_case_and_punctuation() {
    assert!(is_echo(
        "SOUNDS GOOD -- talk Friday!",
        &["Sounds good. Talk Friday."]
    ));
}
