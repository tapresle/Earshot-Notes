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

#[test]
fn does_not_limit_a_question_that_refers_back_to_an_earlier_statement() {
    for question in [
        "Did we reverse what we decided at the start of the meeting?",
        "Did we stick with what we agreed at the start of the meeting?",
        "Did we keep the date we agreed at the start of the meeting?",
        "What replaced the launch date we agreed at the start of the meeting?",
        "Does the final date match what we said at the start of the meeting?",
        "Is it the same as what we said at the start of the meeting?",
        "Did the price go up from what they said at the start of the meeting?",
        "What did we decide at the start of the meeting, and what happened after?",
    ] {
        assert_eq!(meeting_timeframe(question), None, "{question}");
    }
}

#[test]
fn limits_one_period_when_a_question_only_sounds_like_a_comparison() {
    for question in [
        "What changes did we agree on at the end of the meeting?",
        "What did we decide about the schedule change at the end of the meeting?",
        "What is still open at the end of the meeting?",
        "What did we agree to do after the launch at the end of the meeting?",
        "What different options came up at the end of the meeting?",
        "What was the date we agreed at the end of the meeting?",
    ] {
        assert_eq!(
            meeting_timeframe(question),
            Some(MeetingTimeframe::Closing),
            "{question}"
        );
    }
}

#[test]
fn limits_everyday_wordings_of_a_general_question() {
    for question in [
        "What decisions were made at the end?",
        "What did the team decide at the end?",
        "Tell me what happened at the end.",
        "Remind me what we decided at the end.",
        "Can you summarize what we discussed at the end?",
        "What was decided right at the end?",
        "What was the main topic at the end?",
        "What was the first thing we discussed at the end?",
        "What did people talk about at the end?",
        "What was being discussed at the end?",
        "Ok, what did we decide at the end?",
        "Give me a summary of what we discussed at the end of the meeting",
        "List what we decided at the end of the meeting.",
        "I want to know what we agreed at the end of the meeting.",
        "What did we say at the end of the meeting about the date we picked?",
    ] {
        assert_eq!(
            meeting_timeframe(question),
            Some(MeetingTimeframe::Closing),
            "{question}"
        );
    }
}

#[test]
fn only_the_note_takers_own_notes_keep_a_period_from_limiting_the_question() {
    for question in [
        "Did we discuss the release notes at the end of the meeting?",
        "What did Kofi note at the end of the meeting?",
    ] {
        assert_eq!(
            meeting_timeframe(question),
            Some(MeetingTimeframe::Closing),
            "{question}"
        );
    }
    for question in [
        "What do my notes say about the end of the meeting?",
        "What is in my notes at the end of the meeting?",
        "What did I note at the end of the meeting?",
        "What notes did I take at the end of the meeting?",
        "Did I take any notes at the end of the meeting?",
        "Have I taken notes at the end of the call?",
    ] {
        assert_eq!(meeting_timeframe(question), None, "{question}");
    }
}

#[test]
fn does_not_read_the_verb_call_as_the_meeting() {
    for question in [
        "Did we finally decide who should call?",
        "What did we finally decide to call it?",
        "What did we initially call it?",
    ] {
        assert_eq!(meeting_timeframe(question), None, "{question}");
    }
}

#[test]
fn mentions_a_period_even_when_the_question_is_not_clearly_about_it() {
    assert_eq!(
        mentioned_timeframe("What did Priyanka say at the end?"),
        Some(MeetingTimeframe::Closing)
    );
    for question in [
        "What did Priyanka say?",
        "What did we decide at the end of the launch?",
        "What do my notes say at the end?",
    ] {
        assert_eq!(mentioned_timeframe(question), None, "{question}");
    }
}

#[test]
fn searches_for_the_topic_without_the_time_phrase() {
    for (question, expected) in [
        (
            "What action items came up at the end?",
            "what action items up",
        ),
        ("What did Dana say at the end?", "what did dana say"),
        (
            "Did we change what we agreed at the start?",
            "did we change what we agreed",
        ),
        (
            "What is due at the end of the month?",
            "What is due at the end of the month?",
        ),
        ("What did Dana say?", "What did Dana say?"),
    ] {
        assert_eq!(search_text(question), expected, "{question}");
    }
}

#[test]
fn does_not_limit_a_question_about_what_did_not_happen() {
    for question in [
        "What did we not decide at the start?",
        "Why did we not agree at the end?",
        "What did we decide not to do at the end?",
    ] {
        assert_eq!(meeting_timeframe(question), None, "{question}");
    }
    assert_eq!(
        meeting_timeframe("What did we not decide at the start of the meeting?"),
        Some(MeetingTimeframe::Opening)
    );
}
