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
