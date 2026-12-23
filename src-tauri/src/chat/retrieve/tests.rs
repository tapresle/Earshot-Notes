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

#[test]
fn selects_every_note_when_a_notes_request_has_only_filler_words() {
    for question in [
        "Did I write anything down?",
        "What else did I write down?",
        "What did I write down during the meeting?",
        "What things did I list?",
        "What did I jot down earlier today?",
        "Did I note something?",
        "What did I write in the last few minutes?",
        "What did I write in the first part of the meeting?",
        "What did I jot down in the closing minutes?",
        "What did I write down later in the meeting?",
        "What did I write down during the call?",
        "What did I write at the end of the call?",
        "What did I write down so far?",
        "What did I write down for myself?",
        "What is the first thing on my list?",
    ] {
        let chosen = pick(
            question,
            &["- budget", "- move date"],
            &[
                "Anything else during the day?",
                "Priyanka booked the movers.",
            ],
            100,
        );
        assert_eq!(chosen.passages, [0, 1], "{question}");
        assert!(chosen.segments.is_empty(), "{question}");
    }
}

#[test]
fn keeps_the_topic_of_a_notes_request_that_also_has_filler_words() {
    for question in [
        "What else did I note about the budget?",
        "Did I write anything down about the budget during the meeting?",
        "What did I write about the budget at the start?",
    ] {
        let chosen = pick(
            question,
            &["- budget", "- move date"],
            &["Priyanka booked the movers."],
            100,
        );
        assert_eq!(chosen.passages, [0], "{question}");
    }
}

#[test]
fn keeps_a_notes_topic_that_shares_a_word_with_a_time_phrase() {
    for question in [
        "What did I note about the closing?",
        "What did I note about the closing at the start?",
    ] {
        let chosen = pick(
            question,
            &["- budget", "- closing costs for the office"],
            &["Priyanka booked the movers."],
            100,
        );
        assert_eq!(chosen.passages, [1], "{question}");
    }
}

#[test]
fn does_not_match_your_notes_or_other_lines_because_a_question_says_not() {
    let chosen = pick(
        "Why did we not ship?",
        &["- budget", "- ship crates"],
        &[
            "Hello all.",
            "The tests failed, so we could not ship.",
            "Okay.",
            "Filler.",
            "Filler.",
            "Lunch is not here yet.",
        ],
        100,
    );
    assert_eq!(chosen.passages, [1]);
    assert_eq!(chosen.segments, [0, 1, 2]);
}

#[test]
fn does_not_match_a_line_that_says_not_for_a_question_about_your_notes() {
    let segments = [
        "Lunch is not here yet.",
        "Filler.",
        "Filler.",
        "I sent the notes to Kofi.",
        "Filler.",
    ];
    for question in ["What do my notes say?", "What topics are in my notes?"] {
        let chosen = pick(question, &["- budget", "- move date"], &segments, 100);
        assert_eq!(chosen.passages, [0, 1], "{question}");
        assert_eq!(chosen.segments, [2, 3, 4], "{question}");
    }
}

#[test]
fn selects_every_note_for_a_question_about_my_note() {
    for question in ["What does my note say?", "What is in my note?"] {
        let chosen = pick(
            question,
            &["- budget", "- move date"],
            &["Priyanka booked the movers."],
            100,
        );
        assert_eq!(chosen.passages, [0, 1], "{question}");
    }
}

#[test]
fn does_not_select_every_note_when_someone_else_notes_something() {
    for question in [
        "What did Kofi note about the budget?",
        "Did Kofi note the budget in my office?",
    ] {
        let chosen = pick(
            question,
            &["- budget", "- move date"],
            &["Priyanka booked the movers."],
            100,
        );
        assert_eq!(chosen.passages, [0], "{question}");
    }
}

#[test]
fn selects_every_note_for_what_i_noted() {
    for question in [
        "What have I noted?",
        "What have I noted so far?",
        "Anything I noted during the meeting?",
        "Did I not write anything down?",
    ] {
        let chosen = pick(
            question,
            &["- budget", "- move date"],
            &["Kofi noted that rent went up.", "We did not ship."],
            100,
        );
        assert_eq!(chosen.passages, [0, 1], "{question}");
        assert!(chosen.segments.is_empty(), "{question}");
    }
    let chosen = pick(
        "What have I noted about the budget?",
        &["- budget", "- move date"],
        &["Priyanka booked the movers."],
        100,
    );
    assert_eq!(chosen.passages, [0]);
}

#[test]
fn finds_a_line_about_a_note_only_when_a_second_part_asks_for_it() {
    let segments = ["Hello.", "The landlord has the note.", "Okay."];
    let notes = ["- budget"];
    let both = pick(
        "What did I write down, and who has the note?",
        &notes,
        &segments,
        100,
    );
    assert_eq!(both.passages, [0]);
    assert_eq!(both.segments, [0, 1, 2]);
    let only_notes = pick("What did I write down?", &notes, &segments, 100);
    assert_eq!(only_notes.passages, [0]);
    assert!(only_notes.segments.is_empty());
}

#[test]
fn treats_a_two_part_question_with_the_verb_note_as_a_normal_question() {
    let segments = [
        "Kofi spoke.",
        "Badge update.",
        "Thanks.",
        "A long stretch of unrelated discussion before the answer.",
        "Priyanka has the badge.",
        "Another long stretch of unrelated discussion after the answer.",
    ];
    let question = "What did Kofi note, and who has the badge?";
    let chosen = pick(question, &["- budget"], &segments, 10);
    assert!(chosen.passages.is_empty());
    assert_eq!(chosen.segments, [0, 1, 2]);
}
