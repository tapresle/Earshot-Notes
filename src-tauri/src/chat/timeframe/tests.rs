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
