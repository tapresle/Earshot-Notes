use super::*;
use crate::store::{Meeting, NewSegment, NewSummary, Source};

pub(super) fn store() -> Store {
    Store::open_in_memory().unwrap()
}

fn found(store: &Store, query: &str) -> Vec<String> {
    let mut titles = Vec::new();
    let mut after = None;
    loop {
        let page = store.search_meetings(query, after, 2).unwrap();
        titles.extend(page.meetings.into_iter().map(|m: Meeting| m.title));
        match page.next {
            Some(next) => after = Some(next),
            None => return titles,
        }
    }
}

fn say(store: &Store, meeting_id: i64, text: &str) {
    say_at(store, meeting_id, 0, text);
}

pub(super) fn say_at(store: &Store, meeting_id: i64, start_ms: i64, text: &str) -> i64 {
    store
        .insert_segment(NewSegment {
            meeting_id,
            source: Source::Them,
            start_ms,
            end_ms: start_ms + 1000,
            text: text.into(),
            language: None,
            speaker: None,
        })
        .unwrap()
        .id
}

pub(super) fn summarize(store: &Store, meeting_id: i64, body: &str) {
    store
        .insert_summary(NewSummary {
            meeting_id,
            upto_ms: 1000,
            is_final: true,
            body_markdown: body.into(),
            model_id: "test-model".into(),
        })
        .unwrap();
}

#[test]
fn quotes_each_word_as_a_prefix() {
    assert_eq!(
        terms("  budget  review "),
        vec!["\"budget\"*", "\"review\"*"]
    );
    assert_eq!(terms("say \"hi\""), vec!["\"say\"*", "\"\"\"hi\"\"\"*"]);
    assert!(terms(" -- * \" ").is_empty());
    assert_eq!(terms(&"word ".repeat(20)).len(), MAX_SEARCH_WORDS);
}

#[test]
fn finds_meetings_by_title_notes_or_transcript() {
    let store = store();
    store.create_meeting("Budget review").unwrap();
    let notes = store.create_meeting("Planning").unwrap();
    store.update_notes(notes.id, "- move the budget").unwrap();
    let heard = store.create_meeting("Standup").unwrap();
    say(&store, heard.id, "The budget is final.");
    store.create_meeting("Retro").unwrap();

    assert_eq!(
        found(&store, "budget"),
        vec!["Standup", "Planning", "Budget review"]
    );
}

#[test]
fn finds_words_in_the_newest_summary_only() {
    let store = store();
    let meeting = store.create_meeting("Planning").unwrap();
    summarize(&store, meeting.id, "- Hire a designer");
    summarize(&store, meeting.id, "- Hire an engineer");

    assert_eq!(found(&store, "engineer"), vec!["Planning"]);
    assert!(found(&store, "designer").is_empty());
}

#[test]
fn matches_word_prefixes_ignoring_case_and_accents() {
    let store = store();
    store.create_meeting("Café roadmap").unwrap();

    assert_eq!(found(&store, "CAFE"), vec!["Café roadmap"]);
    assert_eq!(found(&store, "road"), vec!["Café roadmap"]);
    assert!(found(&store, "map").is_empty());
}

#[test]
fn needs_every_word_but_not_in_the_same_place() {
    let store = store();
    let both = store.create_meeting("Hiring sync").unwrap();
    store.update_notes(both.id, "Talked to Megan").unwrap();
    say(&store, both.id, "The offer is ready.");
    summarize(&store, both.id, "- Start date is Monday");
    store.create_meeting("Hiring plan").unwrap();

    assert_eq!(found(&store, "hiring megan"), vec!["Hiring sync"]);
    assert_eq!(
        found(&store, "hiring megan offer monday"),
        vec!["Hiring sync"]
    );
    assert!(found(&store, "hiring megan offer tuesday").is_empty());
}

#[test]
fn takes_search_syntax_literally() {
    let store = store();
    store.create_meeting("Q3 OR Q4 planning").unwrap();
    store.create_meeting("Q4 only").unwrap();

    assert_eq!(found(&store, "q3 OR"), vec!["Q3 OR Q4 planning"]);
    assert_eq!(found(&store, "NOT q4"), Vec::<String>::new());
    assert_eq!(found(&store, "\"planning"), vec!["Q3 OR Q4 planning"]);
    assert_eq!(found(&store, "q3*"), vec!["Q3 OR Q4 planning"]);
}

#[test]
fn lists_everything_for_a_query_without_words() {
    let store = store();
    store.create_meeting("One").unwrap();
    store.create_meeting("Two").unwrap();

    assert_eq!(found(&store, "  "), vec!["Two", "One"]);
    assert_eq!(found(&store, "-"), vec!["Two", "One"]);
}

#[test]
fn follows_renames_note_edits_and_deletes() {
    let store = store();
    let meeting = store.create_meeting("Old name").unwrap();
    store.update_notes(meeting.id, "first draft").unwrap();
    say(&store, meeting.id, "spoken words");
    summarize(&store, meeting.id, "written recap");

    store.rename_meeting(meeting.id, "New name").unwrap();
    store.update_notes(meeting.id, "second draft").unwrap();

    assert!(found(&store, "old").is_empty());
    assert!(found(&store, "first").is_empty());
    assert_eq!(found(&store, "new second spoken"), vec!["New name"]);

    store.delete_meeting(meeting.id).unwrap();

    assert!(found(&store, "new").is_empty());
    assert!(found(&store, "spoken").is_empty());
    assert!(found(&store, "recap").is_empty());
    let rows: i64 = store
        .conn()
        .query_row(
            "SELECT (SELECT COUNT(*) FROM meetings_fts)
                      + (SELECT COUNT(*) FROM notes_fts)
                      + (SELECT COUNT(*) FROM transcript_fts)
                      + (SELECT COUNT(*) FROM summaries_fts)",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(rows, 0);
}

#[test]
fn pages_through_matches_newest_first() {
    let store = store();
    for title in ["Sync 1", "Other", "Sync 2", "Sync 3", "Sync 4", "Sync 5"] {
        store.create_meeting(title).unwrap();
    }

    assert_eq!(
        found(&store, "sync"),
        vec!["Sync 5", "Sync 4", "Sync 3", "Sync 2", "Sync 1"]
    );
}

#[test]
fn pages_through_matches_of_every_word() {
    let store = store();
    for title in [
        "Budget sync 1",
        "Budget only",
        "Budget sync 2",
        "Sync only",
        "Budget sync 3",
    ] {
        store.create_meeting(title).unwrap();
    }

    assert_eq!(
        found(&store, "budget sync"),
        vec!["Budget sync 3", "Budget sync 2", "Budget sync 1"]
    );
}

#[test]
fn keeps_the_indexes_consistent() {
    let store = store();
    let meeting = store.create_meeting("Check").unwrap();
    store.update_notes(meeting.id, "notes").unwrap();
    say(&store, meeting.id, "words");
    summarize(&store, meeting.id, "recap");
    store.rename_meeting(meeting.id, "Checked").unwrap();

    let conn = store.conn();
    conn.execute("UPDATE summaries SET body_markdown = 'edited'", [])
        .unwrap();
    for table in [
        "meetings_fts",
        "notes_fts",
        "transcript_fts",
        "summaries_fts",
    ] {
        conn.execute(
            &format!("INSERT INTO {table} ({table}, rank) VALUES ('integrity-check', 1)"),
            [],
        )
        .unwrap_or_else(|e| panic!("{table}: {e}"));
    }
}
