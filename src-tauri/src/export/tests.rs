use super::*;
use crate::marks::Mark;
use crate::store::{Meeting, Source, Summary, TranscriptSegment};

const START: i64 = 1_791_050_400_000;

fn new_york() -> TimeZone {
    TimeZone::get("America/New_York").unwrap()
}

fn meeting() -> ExportMeeting {
    ExportMeeting {
        meeting: Meeting {
            id: 1,
            title: "Design sync".into(),
            created_at: START - 60_000,
            started_at: Some(START),
            ended_at: Some(START + 42 * 60_000),
        },
        notes_markdown: "- dark mode first\n".into(),
        segments: vec![
            segment(
                Source::Me,
                1_378_000,
                "Let's lock the onboarding copy today.",
            ),
            segment(
                Source::Them,
                1_382_000,
                "Agreed, I'll send the final strings tonight.",
            ),
        ],
        marks: Vec::new(),
        summary: Some(summary("## Decisions\n- Ship dark mode first", true)),
        chat: vec![
            chat(ChatRole::User, "Who sends\n the strings?", vec![]),
            chat(
                ChatRole::Assistant,
                "The participant sends them tonight [S1, N1, S9].",
                vec![
                    Citation::Transcript {
                        label: "S1".into(),
                        segment_id: 1_382_000,
                        start_ms: 1_382_000,
                    },
                    Citation::Notes {
                        label: "N1".into(),
                        text: "- dark mode first".into(),
                    },
                ],
            ),
        ],
    }
}

fn chat(role: ChatRole, body: &str, sources: Vec<Citation>) -> ChatMessage {
    ChatMessage {
        id: 1,
        meeting_id: 1,
        role,
        body_markdown: body.into(),
        sources,
        model_id: None,
        created_at: START,
    }
}

fn segment(source: Source, start_ms: i64, text: &str) -> TranscriptSegment {
    TranscriptSegment {
        id: start_ms,
        meeting_id: 1,
        source,
        start_ms,
        end_ms: start_ms + 3000,
        text: text.into(),
        language: Some("en".into()),
        speaker: None,
        edited: false,
    }
}

fn summary(body: &str, is_final: bool) -> Summary {
    Summary {
        id: 1,
        meeting_id: 1,
        upto_ms: 754_000,
        is_final,
        body_markdown: body.into(),
        model_id: "gemma".into(),
        created_at: START,
        edited: false,
        can_restore: false,
    }
}

#[test]
fn renders_summary_then_notes_then_chat_then_transcript() {
    assert_eq!(
        render_meeting(&meeting(), &new_york()),
        "---
title: \"Design sync\"
date: 2026-10-03T14:00:00-04:00
duration: 42m
---

# Design sync

## Summary

### Decisions
- Ship dark mode first

## My notes

- dark mode first

## Chat

**You:** Who sends the strings?

The participant sends them tonight [00:23:02, My notes].

## Transcript

**Me** [00:22:58] Let's lock the onboarding copy today.
**Meeting Participants** [00:23:02] Agreed, I'll send the final strings tonight.
"
    );
}

#[test]
fn names_the_participant_who_spoke_when_known() {
    let mut m = meeting();
    m.segments[1].speaker = Some("Ava Stone".into());

    let out = render_meeting(&m, &new_york());

    assert!(out.contains(
        "**Me** [00:22:58] Let's lock the onboarding copy today.\n**Ava Stone** [00:23:02] Agreed"
    ));
}

#[test]
fn shows_marked_lines_in_bold_and_leaves_the_notes_alone() {
    let mut m = meeting();
    m.marks = vec![Mark::at(1, 1_381_500)];

    let out = render_meeting(&m, &new_york());

    assert!(out.contains(
        "**Me** [00:22:58] **Let's lock the onboarding copy today.**\n**Meeting Participants** [00:23:02] Agreed, I'll send the final strings tonight.\n"
    ), "{out}");
    assert!(out.contains("## My notes\n\n- dark mode first\n\n"));
}

#[test]
fn marks_a_partial_summary() {
    let mut m = meeting();
    m.summary = Some(summary("- so far", false));

    let out = render_meeting(&m, &new_york());

    assert!(out.contains(
        "## Summary\n\n_Partial summary, up to 00:12:34 into the meeting._\n\n- so far\n"
    ));
}

#[test]
fn writes_the_partial_summary_line_as_the_window_does() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../../tests/fixtures/shared/partial-summary.json"
    ))
    .unwrap();

    for case in cases {
        let mut partial = summary("- so far", false);
        partial.upto_ms = case["uptoMs"].as_i64().unwrap();
        let mut m = meeting();
        m.summary = Some(partial);

        let out = render_meeting(&m, &new_york());

        let line = case["line"].as_str().unwrap();
        assert!(
            out.contains(&format!("## Summary\n\n_{line}_\n\n")),
            "{line}"
        );
    }
}

#[test]
fn keeps_the_same_shape_when_sections_are_empty() {
    let mut m = meeting();
    m.summary = None;
    m.notes_markdown = "  \n".into();
    m.segments.clear();
    m.chat.clear();
    m.meeting.started_at = None;
    m.meeting.ended_at = None;

    let out = render_meeting(&m, &new_york());

    assert!(out.contains("## Summary\n\n_No summary yet._\n\n## My notes\n\n_No notes._\n\n## Chat\n\n_No chat._\n\n## Transcript\n\n_No transcript._\n"));
    assert!(!out.contains("duration:"));
    assert!(out.contains("date: 2026-10-03T13:59:00-04:00"));
}

#[test]
fn uses_the_offset_in_effect_on_the_meeting_date() {
    let mut m = meeting();
    m.meeting.started_at = Some(START - 120 * 24 * 3_600_000);
    let january = START + 100 * 24 * 3_600_000;

    assert!(render_meeting(&m, &new_york()).contains("-04:00"));
    m.meeting.started_at = Some(january);
    assert!(render_meeting(&m, &new_york()).contains("-05:00"));
}

#[test]
fn escapes_the_title_in_front_matter() {
    let mut m = meeting();
    m.meeting.title = "Q4: \"big\" plan\\next".into();

    assert!(render_meeting(&m, &new_york()).contains("title: \"Q4: \\\"big\\\" plan\\\\next\"\n"));
}

#[test]
fn formats_long_durations_with_hours() {
    assert_eq!(duration(65 * 60_000), "1h 05m");
    assert_eq!(duration(29_000), "0m");
    assert_eq!(duration(90_000), "2m");
}

#[test]
fn demotes_headings_but_not_code_or_tags() {
    let input = "# Top\n#hashtag\n```\n# comment\n```\n###### Deepest";

    assert_eq!(
        demote_headings(input),
        "## Top\n#hashtag\n```\n# comment\n```\n###### Deepest"
    );
}

#[test]
fn builds_file_names_from_the_date_and_title() {
    assert_eq!(
        file_name(&meeting(), &new_york()),
        "2026-10-03-design-sync.md"
    );
    assert_eq!(
        slug("  Q4 Planning: Budget & Hiring!! "),
        "q4-planning-budget-hiring"
    );
    assert_eq!(slug("会議"), "meeting");
    assert_eq!(slug(&"word ".repeat(30)).len(), 59);
}

#[test]
fn writes_one_file_per_meeting_without_overwriting() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("2026-10-03-design-sync.md"), "keep me").unwrap();
    let meetings = vec![meeting(), meeting()];

    let report = write_meetings(&meetings, dir.path(), &new_york());

    assert!(report.failed.is_empty(), "{report:?}");
    let names: Vec<String> = report
        .written
        .iter()
        .map(|p| {
            Path::new(p)
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(
        names,
        vec!["2026-10-03-design-sync-2.md", "2026-10-03-design-sync-3.md"]
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("2026-10-03-design-sync.md")).unwrap(),
        "keep me"
    );
    assert!(
        std::fs::read_to_string(&report.written[0])
            .unwrap()
            .starts_with("---\ntitle:")
    );
}

#[test]
fn reports_each_failure_and_keeps_going() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("does-not-exist");
    let mut second = meeting();
    second.meeting.title = "Retro".into();

    let report = write_meetings(&[meeting(), second], &missing, &new_york());

    assert!(report.written.is_empty());
    let titles: Vec<&str> = report.failed.iter().map(|f| f.title.as_str()).collect();
    assert_eq!(titles, vec!["Design sync", "Retro"]);
}

#[test]
fn writes_a_single_meeting_to_the_chosen_path() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("chosen.md");
    std::fs::write(&path, "old").unwrap();

    write_meeting(&meeting(), &path, &new_york()).unwrap();

    assert!(
        std::fs::read_to_string(&path)
            .unwrap()
            .contains("# Design sync")
    );
}
