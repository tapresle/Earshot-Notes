use super::super::tests::{say_at, store, summarize};
use super::*;

fn matches(store: &Store, query: &str) -> Vec<MeetingMatches> {
    store.search_meetings(query, None, 50).unwrap().matches
}

fn best(store: &Store, query: &str) -> Match {
    let mut found = matches(store, query);
    assert_eq!(found.len(), 1, "{found:?}");
    found.remove(0).best
}

fn shown(found: &Match) -> String {
    found
        .excerpt
        .iter()
        .map(|piece| match piece.matched {
            true => format!("[{}]", piece.text),
            false => piece.text.clone(),
        })
        .collect()
}

#[test]
fn points_a_transcript_match_at_its_line() {
    let store = store();
    let meeting = store.create_meeting("Standup").unwrap();
    say_at(&store, meeting.id, 0, "Good morning.");
    let line = say_at(&store, meeting.id, 4000, "The Café budget is final.");

    let found = best(&store, "cafe budg");

    assert_eq!(found.place, Place::Transcript);
    assert_eq!(shown(&found), "The [Café] [budget] is final.");
    assert_eq!(found.segment_id, Some(line));
    assert_eq!(found.start_ms, Some(4000));
    assert_eq!(found.passage, None);
}

#[test]
fn points_a_notes_match_at_its_whole_line_and_hides_the_markup() {
    let store = store();
    let meeting = store.create_meeting("Planning").unwrap();
    store
        .update_notes(meeting.id, "# Agenda\n  - **Budget:** move `it`\n- Lunch")
        .unwrap();

    let found = best(&store, "budget");

    assert_eq!(found.place, Place::Notes);
    assert_eq!(shown(&found), "[Budget]: move it");
    assert_eq!(found.passage.as_deref(), Some("  - **Budget:** move `it`"));
    assert_eq!(found.segment_id, None);
    assert_eq!(found.start_ms, None);
}

#[test]
fn shows_the_newest_summary_and_never_an_older_one() {
    let store = store();
    let meeting = store.create_meeting("Planning").unwrap();
    store.update_notes(meeting.id, "hiring").unwrap();
    summarize(&store, meeting.id, "- Hire a hiring designer");
    summarize(&store, meeting.id, "## Decisions\n- Hire an engineer");

    let found = best(&store, "engineer");
    assert_eq!(found.place, Place::Summary);
    assert_eq!(shown(&found), "Hire an [engineer]");
    assert_eq!(found.passage, None);

    assert_eq!(best(&store, "hiring").place, Place::Notes);
    assert_eq!(matches(&store, "hiring")[0].total, 1);
}

#[test]
fn prefers_the_match_with_the_most_search_words() {
    let store = store();
    let meeting = store.create_meeting("Sync").unwrap();
    store.update_notes(meeting.id, "budget budget").unwrap();
    summarize(&store, meeting.id, "The budget.");
    say_at(&store, meeting.id, 0, "A budget for March.");

    let found = best(&store, "budget march");

    assert_eq!(found.place, Place::Transcript);
    assert_eq!(shown(&found), "A [budget] for [March].");
}

#[test]
fn breaks_a_tie_with_notes_then_summary_then_the_earliest_line() {
    let store = store();
    let meeting = store.create_meeting("Sync").unwrap();
    say_at(&store, meeting.id, 9000, "Later budget.");
    say_at(&store, meeting.id, 1000, "Earlier budget.");
    assert_eq!(shown(&best(&store, "budget")), "Earlier [budget].");

    summarize(&store, meeting.id, "Summary budget.");
    assert_eq!(best(&store, "budget").place, Place::Summary);

    store.update_notes(meeting.id, "My budget.").unwrap();
    assert_eq!(best(&store, "budget").place, Place::Notes);
}

#[test]
fn counts_each_line_once_and_identical_written_lines_once() {
    let store = store();
    let meeting = store.create_meeting("Sync").unwrap();
    store
        .update_notes(
            meeting.id,
            "- budget budget\n- other\n- budget budget\n- budget B",
        )
        .unwrap();
    say_at(&store, meeting.id, 0, "budget");
    say_at(&store, meeting.id, 1000, "budget");

    assert_eq!(matches(&store, "budget")[0].total, 4);
}

#[test]
fn gives_no_match_for_a_title_or_for_no_words() {
    let store = store();
    let meeting = store.create_meeting("Budget review").unwrap();
    store.update_notes(meeting.id, "agenda").unwrap();

    let page = store.search_meetings("budget", None, 50).unwrap();
    assert_eq!(page.meetings.len(), 1);
    assert!(page.matches.is_empty());

    let page = store.search_meetings(" - ", None, 50).unwrap();
    assert_eq!(page.meetings.len(), 1);
    assert!(page.matches.is_empty());
}

#[test]
fn shows_the_words_that_are_not_in_the_title() {
    let store = store();
    let meeting = store.create_meeting("Hiring sync").unwrap();
    store.update_notes(meeting.id, "Talked to Megan").unwrap();

    assert_eq!(shown(&best(&store, "hiring megan")), "Talked to [Megan]");
}

#[test]
fn gives_matches_only_for_the_meetings_on_the_page() {
    let store = store();
    let mut ids = Vec::new();
    for n in 0..3 {
        let meeting = store.create_meeting(&format!("Sync {n}")).unwrap();
        store.update_notes(meeting.id, "budget").unwrap();
        ids.push(meeting.id);
    }

    let first = store.search_meetings("budget", None, 2).unwrap();
    let second = store.search_meetings("budget", first.next, 2).unwrap();

    let on = |matches: &[MeetingMatches]| -> Vec<i64> {
        matches.iter().map(|found| found.meeting_id).collect()
    };
    assert_eq!(on(&first.matches), vec![ids[2], ids[1]]);
    assert_eq!(on(&second.matches), vec![ids[0]]);
}

#[test]
fn survives_control_characters_in_the_text() {
    let store = store();
    let meeting = store.create_meeting("Sync").unwrap();
    store
        .update_notes(meeting.id, "\u{3}é\u{2} budget \u{2}é")
        .unwrap();

    assert!(shown(&best(&store, "budget")).contains("budget"));
}

#[test]
fn lists_every_match_of_one_meeting_best_first() {
    let store = store();
    let other = store.create_meeting("Other").unwrap();
    store.update_notes(other.id, "budget march").unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    say_at(&store, meeting.id, 2000, "The budget again.");
    say_at(&store, meeting.id, 1000, "The budget for March.");
    say_at(&store, meeting.id, 0, "Good morning.");
    summarize(&store, meeting.id, "- March is busy");
    store.update_notes(meeting.id, "my budget").unwrap();

    let found = store.meeting_matches(meeting.id, "budget march").unwrap();

    assert_eq!(
        found.iter().map(shown).collect::<Vec<_>>(),
        vec![
            "The [budget] for [March].",
            "my [budget]",
            "[March] is busy",
            "The [budget] again.",
        ]
    );
    assert_eq!(found[0], best_of(&store, meeting.id, "budget march"));
}

#[test]
fn lists_at_most_fifty_matches_but_counts_all() {
    let store = store();
    let meeting = store.create_meeting("Sync").unwrap();
    for n in 0..60 {
        say_at(&store, meeting.id, n * 1000, "budget");
    }

    assert_eq!(matches(&store, "budget")[0].total, 60);
    let found = store.meeting_matches(meeting.id, "budget").unwrap();
    assert_eq!(found.len(), MAX_MATCHES);
    assert_eq!(found[49].start_ms, Some(49_000));
}

#[test]
fn lists_no_matches_without_words_or_without_the_meeting() {
    let store = store();
    let meeting = store.create_meeting("Sync").unwrap();
    store.update_notes(meeting.id, "budget").unwrap();

    assert!(store.meeting_matches(meeting.id, " - ").unwrap().is_empty());
    assert!(store.meeting_matches(99, "budget").unwrap().is_empty());
}

fn best_of(store: &Store, meeting_id: i64, query: &str) -> Match {
    matches(store, query)
        .into_iter()
        .find(|found| found.meeting_id == meeting_id)
        .unwrap()
        .best
}

#[test]
fn marks_a_word_once_when_two_search_words_match_it() {
    let store = store();
    let meeting = store.create_meeting("Sync").unwrap();
    store.update_notes(meeting.id, "The budget.").unwrap();

    assert_eq!(shown(&best(&store, "bud budget")), "The [budget].");
}

#[test]
fn marks_a_phrase_that_continues_on_the_next_line() {
    let store = store();
    let meeting = store.create_meeting("Sync").unwrap();
    store
        .update_notes(meeting.id, "ship follow\nup now")
        .unwrap();

    let found = store.meeting_matches(meeting.id, "follow-up").unwrap();

    assert_eq!(
        found.iter().map(shown).collect::<Vec<_>>(),
        vec!["ship [follow]", "[up] now"]
    );
}

#[test]
fn lists_as_many_matches_as_the_window_expects() {
    let shared: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/shared/search-matches.json"
    ))
    .unwrap();

    assert_eq!(shared["maxListed"], MAX_MATCHES);
}
