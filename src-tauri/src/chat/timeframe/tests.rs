use super::*;

#[test]
fn does_not_limit_comparisons_or_time_words_that_describe_a_topic() {
    for question in [
        "How did the launch decision change between the start and near the end?",
        "What did we decide halfway through onboarding?",
        "What is at the end of the meeting notes?",
    ] {
        assert_eq!(meeting_timeframe(question), None, "{question}");
    }
    assert_eq!(
        meeting_timeframe(
            "Near the end of the meeting, what did we decide between Friday and Monday?"
        ),
        Some(MeetingTimeframe::Closing)
    );
}

#[test]
fn recognizes_paraphrased_single_periods() {
    for (question, expected) in [
        (
            "What did we decide initially in the meeting?",
            MeetingTimeframe::Opening,
        ),
        (
            "What did we talk about early on in the meeting?",
            MeetingTimeframe::Opening,
        ),
        (
            "What happened in the first part of the meeting?",
            MeetingTimeframe::Opening,
        ),
        (
            "Midway through the meeting, what changed?",
            MeetingTimeframe::Middle,
        ),
        (
            "What was happening midway through the call?",
            MeetingTimeframe::Middle,
        ),
        (
            "What did we decide finally in the meeting?",
            MeetingTimeframe::Closing,
        ),
        (
            "What happened late on in the call?",
            MeetingTimeframe::Closing,
        ),
        (
            "What happened in the last part of the meeting?",
            MeetingTimeframe::Closing,
        ),
        (
            "What happened in the last few minutes?",
            MeetingTimeframe::Closing,
        ),
        (
            "What happened in the closing minutes?",
            MeetingTimeframe::Closing,
        ),
    ] {
        assert_eq!(meeting_timeframe(question), Some(expected), "{question}");
    }
    for question in [
        "What happened in the first part of the launch?",
        "What happened midway through onboarding?",
        "What happened in the last few minutes of onboarding?",
        "Initially, what budget did we approve?",
        "What was the budget finally?",
        "Early on, who approved the vendor contract?",
        "Finally, what did Priyanka say about pricing?",
        "Late on Friday, what happened?",
        "What did we decide not at the start but later?",
        "What did we decide never at the end?",
    ] {
        assert_eq!(meeting_timeframe(question), None, "{question}");
    }
}

#[test]
fn does_not_limit_a_topic_period_paired_with_a_meeting_period() {
    for question in [
        "What did we decide at the start of the launch and at the end of the meeting?",
        "What changed in the middle of onboarding and near the end of the meeting?",
        "What happened at the start of the launch, and what was decided late in the meeting?",
    ] {
        assert_eq!(meeting_timeframe(question), None, "{question}");
    }
    assert_eq!(
        meeting_timeframe("At the start of the meeting, what did we decide at the start?"),
        Some(MeetingTimeframe::Opening)
    );
}

#[test]
fn does_not_limit_a_topic_that_only_sits_near_a_time_phrase() {
    for question in [
        "What did they say about the button in the middle?",
        "What happens at the end if the migration fails?",
        "Is there a quiz at the end for new hires?",
        "Who finally agreed to call the vendor?",
        "What was initially proposed for the meeting room?",
        "Finally, who is running the next meeting?",
        "Finally, what did we discuss in the meeting?",
        "What did we say about pricing at the start?",
    ] {
        assert_eq!(meeting_timeframe(question), None, "{question}");
    }
}

#[test]
fn limits_a_topic_when_the_time_phrase_names_the_meeting() {
    for (question, expected) in [
        (
            "What did we say about pricing at the start of the meeting?",
            MeetingTimeframe::Opening,
        ),
        (
            "What did Priyanka say about pricing midway through the call?",
            MeetingTimeframe::Middle,
        ),
        (
            "What did Priyanka promise late in the meeting?",
            MeetingTimeframe::Closing,
        ),
    ] {
        assert_eq!(meeting_timeframe(question), Some(expected), "{question}");
    }
}

#[test]
fn does_not_limit_a_question_that_compares_a_period_with_another_time() {
    for question in [
        "What did we decide at the start that we later reversed?",
        "What did we decide at the start of the meeting that we later reversed?",
        "Did we change what we agreed at the start?",
        "Did we change what we agreed at the start of the meeting?",
        "What have we decided since we talked at the start of the meeting?",
        "Do we still want what we agreed at the start of the meeting?",
        "How does the price now compare with the price at the start of the meeting?",
        "Is the date different from what we agreed at the start of the meeting?",
    ] {
        assert_eq!(meeting_timeframe(question), None, "{question}");
    }
}

#[test]
fn limits_general_questions_about_one_period() {
    for (question, expected) in [
        ("What changed at the end?", MeetingTimeframe::Closing),
        ("Did anything change at the end?", MeetingTimeframe::Closing),
        ("What was going on at the end?", MeetingTimeframe::Closing),
        (
            "What things did we discuss at the start?",
            MeetingTimeframe::Opening,
        ),
        (
            "Did anyone raise anything else at the end?",
            MeetingTimeframe::Closing,
        ),
        (
            "What did we conclude at the end?",
            MeetingTimeframe::Closing,
        ),
        ("Who spoke at the start?", MeetingTimeframe::Opening),
        (
            "What topics came up at the start?",
            MeetingTimeframe::Opening,
        ),
        (
            "What did we discuss later in the meeting?",
            MeetingTimeframe::Closing,
        ),
    ] {
        assert_eq!(meeting_timeframe(question), Some(expected), "{question}");
    }
}
