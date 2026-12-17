use super::*;

fn heard(store: &Store, source: Source, start_ms: i64, end_ms: i64, text: &str) -> Saved {
    store
        .insert_transcribed_segment(NewSegment {
            meeting_id: 1,
            source,
            start_ms,
            end_ms,
            text: text.into(),
            language: Some("en".into()),
            speaker: None,
        })
        .unwrap()
}

fn texts(store: &Store) -> Vec<(Source, String)> {
    store
        .list_segments(1)
        .unwrap()
        .into_iter()
        .map(|s| (s.source, s.text))
        .collect()
}

fn store() -> Store {
    let store = Store::open_in_memory().unwrap();
    store.create_meeting("Sync").unwrap();
    store
}

#[test]
fn drops_an_echo_that_arrives_after_its_participant_line() {
    let store = store();
    heard(
        &store,
        Source::Them,
        10_000,
        14_000,
        "I'll send the final strings tonight.",
    );

    let echo = heard(
        &store,
        Source::Me,
        10_300,
        14_200,
        "I'll send the final strings tonight",
    );

    assert_eq!(echo, Saved::default());
    assert_eq!(
        texts(&store),
        [(Source::Them, "I'll send the final strings tonight.".into())]
    );
}

#[test]
fn removes_an_echo_that_arrived_before_its_participant_line() {
    let store = store();
    let echo = heard(
        &store,
        Source::Me,
        10_300,
        14_200,
        "I'll send the final strings tonight",
    );

    let theirs = heard(
        &store,
        Source::Them,
        10_000,
        14_000,
        "I'll send the final strings tonight.",
    );

    assert_eq!(theirs.removed, vec![echo.segment.unwrap().id]);
    assert_eq!(
        texts(&store),
        [(Source::Them, "I'll send the final strings tonight.".into())]
    );
}

#[test]
fn keeps_what_you_said_around_the_same_time() {
    let store = store();
    heard(
        &store,
        Source::Them,
        10_000,
        14_000,
        "I'll send the final strings tonight.",
    );

    let mine = heard(
        &store,
        Source::Me,
        14_500,
        16_000,
        "Great, can you copy Sam on that?",
    );

    assert!(mine.segment.is_some());
    assert_eq!(texts(&store).len(), 2);
}

#[test]
fn keeps_a_repeat_from_much_later() {
    let store = store();
    heard(
        &store,
        Source::Them,
        10_000,
        14_000,
        "I'll send the final strings tonight.",
    );

    let quoted = heard(
        &store,
        Source::Me,
        70_000,
        73_000,
        "I'll send the final strings tonight",
    );

    assert!(quoted.segment.is_some());
}

#[test]
fn compares_the_vocabulary_corrected_text() {
    let store = store();
    store
        .set_vocabulary(
            &crate::vocabulary::Vocabulary::new(vec![crate::vocabulary::Term {
                term: "Bluefin Ledger".into(),
                heard_as: vec!["blue fin ledger".into()],
            }])
            .unwrap(),
        )
        .unwrap();
    heard(&store, Source::Them, 0, 3000, "Send it to Bluefin Ledger.");

    let echo = heard(&store, Source::Me, 200, 3300, "send it to blue fin ledger");

    assert!(echo.segment.is_none());
}

const THEIRS: &str = "We moved the invoices over to the new ledger yesterday.";
const MIXED: &str =
    "we moved the invoices over to the ledger yesterday, okay, can you send me the totals";

#[test]
fn keeps_your_words_from_a_segment_that_arrives_mixed_with_echo() {
    let store = store();
    heard(&store, Source::Them, 10_000, 14_000, THEIRS);

    let mine = heard(&store, Source::Me, 10_200, 17_000, MIXED);

    assert_eq!(
        mine.segment.map(|s| s.text).as_deref(),
        Some("okay, can you send me the totals")
    );
}

#[test]
fn removes_echo_from_an_earlier_segment_when_its_source_arrives() {
    let store = store();
    let mine = heard(&store, Source::Me, 10_200, 17_000, MIXED)
        .segment
        .unwrap();

    let theirs = heard(&store, Source::Them, 10_000, 14_000, THEIRS);

    assert!(theirs.removed.is_empty());
    assert_eq!(theirs.updated.len(), 1);
    assert_eq!(theirs.updated[0].id, mine.id);
    assert_eq!(theirs.updated[0].text, "okay, can you send me the totals");
    assert_eq!(
        texts(&store),
        [
            (Source::Them, THEIRS.into()),
            (Source::Me, "okay, can you send me the totals".into())
        ]
    );
}

#[test]
fn leaves_a_segment_without_echo_alone_when_a_participant_line_arrives() {
    let store = store();
    heard(
        &store,
        Source::Me,
        10_200,
        13_000,
        "Can you have that done by Thursday?",
    );

    let theirs = heard(&store, Source::Them, 10_000, 14_000, THEIRS);

    assert!(theirs.removed.is_empty() && theirs.updated.is_empty());
}

#[test]
fn keeps_vocabulary_corrections_in_a_segment_that_lost_echo() {
    let store = store();
    store
        .set_vocabulary(
            &crate::vocabulary::Vocabulary::new(vec![crate::vocabulary::Term {
                term: "Bluefin Ledger".into(),
                heard_as: vec!["blue fin ledger".into()],
            }])
            .unwrap(),
        )
        .unwrap();
    heard(
        &store,
        Source::Me,
        10_200,
        17_000,
        "we moved the invoices over to the ledger yesterday, okay, send the blue fin ledger totals",
    );

    heard(&store, Source::Them, 10_000, 14_000, THEIRS);

    let text = |store: &Store| {
        texts(store)
            .into_iter()
            .find(|(s, _)| *s == Source::Me)
            .unwrap()
            .1
    };
    assert_eq!(text(&store), "okay, send the Bluefin Ledger totals");
    store.set_vocabulary(&store.vocabulary().unwrap()).unwrap();
    assert_eq!(text(&store), "okay, send the Bluefin Ledger totals");
}
