use super::*;

fn words(cost: Doc, passages: &[&str], segments: &[&str]) -> usize {
    match cost {
        Doc::Passage(i) => passages[i].split_whitespace().count(),
        Doc::Segment(i) => segments[i].split_whitespace().count(),
    }
}

fn pick(question: &str, passages: &[&str], segments: &[&str], budget: usize) -> Selection {
    select(question, passages, segments, budget, &mut |d| {
        words(d, passages, segments)
    })
}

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
fn keeps_meaningful_words_and_matches_word_forms() {
    let found = terms("What did we decide about the tickets? Who's testing ENG-4012?");

    assert_eq!(
        found,
        ["decid", "ticket", "test", "eng", "4012"]
            .into_iter()
            .map(String::from)
            .collect::<HashSet<_>>()
    );
    assert!(terms("decided").is_subset(&terms("We decide Friday")));
    assert!(terms("classes").contains("class"));
    assert!(terms("class").contains("class"));
}

#[test]
fn picks_matching_segments_with_their_neighbors() {
    let segments = [
        "Morning everyone.",
        "Quick update on hiring.",
        "The launch date moves to May 4.",
        "Because QA needs another week.",
        "Anything else?",
        "Lunch is at noon.",
    ];

    let chosen = pick("When is the launch?", &[], &segments, 100);

    assert_eq!(chosen.segments, [1, 2, 3]);
    assert!(chosen.passages.is_empty());
}

#[test]
fn picks_matching_note_passages_alone() {
    let passages = ["- Launch: May 4", "- Hiring: two roles open", "- Budget"];

    let chosen = pick("hiring plans", &passages, &["Hello there."], 100);

    assert_eq!(chosen.passages, [1]);
    assert!(chosen.segments.is_empty());
}

#[test]
fn picks_every_note_passage_for_a_question_about_the_notes() {
    let passages = ["- budget", "- move date", "- Harbor Street vs Elm Court"];
    let segments = [
        "Morning everyone.",
        "The list of rooms is on the wiki.",
        "Filler about nothing.",
        "Filler again here.",
        "Lunch is at noon.",
    ];

    let chosen = pick(
        "What topics did I list in my notes?",
        &passages,
        &segments,
        100,
    );

    assert_eq!(chosen.passages, [0, 1, 2]);
    assert_eq!(chosen.segments, [0, 1, 2]);
}

#[test]
fn selects_notes_when_asked_what_the_note_taker_listed() {
    let chosen = pick(
        "What topics did I list?",
        &["- budget", "- move date", "- Harbor Street vs Elm Court"],
        &["The list of rooms is on the wiki."],
        100,
    );

    assert_eq!(chosen.passages, [0, 1, 2]);
}

#[test]
fn selects_notes_for_paraphrased_what_the_note_taker_wrote() {
    for question in [
        "What did I note?",
        "What was on my list?",
        "What topics were in my list?",
        "What did I jot?",
        "What did I record?",
        "What did I write?",
    ] {
        let chosen = pick(
            question,
            &["- budget", "- move date", "- Harbor Street vs Elm Court"],
            &[
                "The list of rooms is on the wiki.",
                "Priyanka booked the movers.",
            ],
            100,
        );
        assert_eq!(chosen.passages, [0, 1, 2], "{question}");
        assert!(chosen.segments.is_empty(), "{question}");
    }
}

#[test]
fn selects_only_the_matching_passage_for_a_topic_anchored_what_i_wrote() {
    for question in [
        "What did I note about the budget?",
        "Did I write anything about the budget?",
        "What did I record about the budget?",
    ] {
        let chosen = pick(
            question,
            &["- top 3 projects", "- contractor budget"],
            &["What would two contractors cost?", "Filler text here."],
            100,
        );
        assert_eq!(chosen.passages, [1], "{question}");
        assert!(chosen.segments.is_empty(), "{question}");
    }
}

#[test]
fn selects_notes_and_transcript_evidence_for_a_paraphrased_two_part_question() {
    let chosen = pick(
        "What was on my list, and what did the contractor quote?",
        &["- budget", "- move date"],
        &[
            "We can get started.",
            "The contractor quoted six thousand dollars.",
            "That's all for now.",
        ],
        24,
    );

    assert_eq!(chosen.passages, [0, 1]);
    assert!(chosen.segments.contains(&1));
}

#[test]
fn selects_notes_and_transcript_evidence_for_a_two_part_question() {
    for question in [
        "What did I jot down, and what did the contractor quote?",
        "What did the contractor quote, and what did I jot down?",
    ] {
        let chosen = pick(
            question,
            &["- budget", "- move date"],
            &[
                "We can get started.",
                "The contractor quoted six thousand dollars.",
                "That's all for now.",
            ],
            24,
        );

        assert_eq!(chosen.passages, [0, 1], "{question}");
        assert!(chosen.segments.contains(&1), "{question}");
    }
}

#[test]
fn does_not_retrieve_transcript_matches_for_words_that_only_describe_the_notes_request() {
    let chosen = pick(
        "What did I write down, and who booked the movers?",
        &["- budget", "- move date"],
        &[
            "First, write the status down.",
            "Start of an unrelated update.",
            "Here is the status.",
            "One more detail.",
            "Back to the move.",
            "Priyanka booked the movers.",
            "Time to go.",
        ],
        100,
    );

    assert_eq!(chosen.passages, [0, 1]);
    assert_eq!(chosen.segments, [4, 5, 6]);
}

#[test]
fn prefers_rare_words_when_the_budget_is_tight() {
    let segments = [
        "The deploy went fine.",
        "Filler about nothing.",
        "Filler again here.",
        "Another deploy note.",
        "Filler once more.",
        "Filler to separate.",
        "Deploy failed with error 4012.",
        "Filler at the end.",
    ];

    let chosen = pick("deploy error 4012", &[], &segments, 12);

    assert_eq!(chosen.segments, [5, 6, 7]);
}

#[test]
fn sends_a_matching_line_when_its_neighbors_do_not_fit() {
    let segments = [
        "A long stretch of unrelated discussion before the answer.",
        "Launch moved to Friday.",
        "Another long stretch of unrelated discussion after the answer.",
    ];

    assert_eq!(pick("When is the launch?", &[], &segments, 4).segments, [1]);
    assert!(pick("When is the launch?", &[], &segments, 3).is_empty());
}

#[test]
fn keeps_a_matching_line_without_neighbors_when_the_notes_leave_room_for_it() {
    let segments = [
        "A long stretch of unrelated discussion before the answer.",
        "The contractor quoted six thousand dollars.",
        "Another long stretch of unrelated discussion after the answer.",
    ];
    let question = "What did I jot down, and what did the contractor quote?";
    let passages = ["- check the launch budget"];
    let chosen = pick(question, &passages, &segments, 11);
    assert_eq!(chosen.passages, [0]);
    assert_eq!(chosen.segments, [1]);

    let chosen = pick(question, &passages, &segments, 10);
    assert!(chosen.passages.is_empty());
    assert_eq!(chosen.segments, [1]);
}

#[test]
fn keeps_a_lone_matching_line_after_a_passage_when_its_neighbors_do_not_fit() {
    let segments = [
        "one two three four five six seven eight nine ten",
        "Launch moved to Friday.",
        "another long stretch of unrelated discussion after the answer here now",
    ];
    let chosen = pick("When is the launch?", &["- launch"], &segments, 6);
    assert_eq!(chosen.passages, [0]);
    assert_eq!(chosen.segments, [1]);

    let chosen = pick("When is the launch?", &["- launch"], &segments, 5);
    assert_eq!(chosen.passages, [0]);
    assert!(chosen.segments.is_empty());
}

#[test]
fn keeps_a_higher_ranked_line_without_neighbors_before_weaker_matches() {
    let segments = [
        "Hello.",
        "Contractor update.",
        "Thanks.",
        "A long stretch of unrelated discussion before the answer.",
        "The contractor quoted six thousand dollars.",
        "Another long stretch of unrelated discussion after the answer.",
    ];
    let passages = ["- check the launch budget"];

    for question in [
        "What did I jot down, and what did the contractor quote?",
        "What do my notes say, and what did the contractor quote?",
        "What do my notes say And what did the contractor quote?",
        "What did I jot down And what did the contractor quote?",
    ] {
        let chosen = pick(question, &passages, &segments, 15);
        assert_eq!(chosen.passages, [0], "{question}");
        assert_eq!(chosen.segments, [0, 1, 2, 4], "{question}");
    }
}

#[test]
fn selects_nothing_when_nothing_matches() {
    let chosen = pick("budget", &["- Launch"], &["Hello.", "Bye."], 100);

    assert!(chosen.is_empty());
}

#[test]
fn selects_nothing_for_a_question_of_stop_words() {
    let chosen = pick(
        "What did they say?",
        &[],
        &["They said what they did."],
        100,
    );

    assert!(chosen.is_empty());
}
