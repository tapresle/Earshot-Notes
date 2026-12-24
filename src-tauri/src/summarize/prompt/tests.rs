use super::*;
use crate::store::Source;

fn segment(source: Source, start_ms: i64, text: &str) -> TranscriptSegment {
    TranscriptSegment {
        id: 1,
        meeting_id: 1,
        source,
        start_ms,
        end_ms: start_ms + 1000,
        text: text.into(),
        language: None,
        speaker: None,
        edited: false,
    }
}

#[test]
fn formats_transcript_lines_with_speaker_and_time() {
    assert_eq!(
        transcript_line(&segment(Source::Them, 725_000, "Ship it.")),
        "[12:05] Meeting Participants: Ship it."
    );
    assert_eq!(
        transcript_line(&segment(Source::Me, 3_725_000, "Agreed.")),
        "[1:02:05] Me: Agreed."
    );
}

#[test]
fn names_the_participant_who_spoke_when_known() {
    let named = TranscriptSegment {
        speaker: Some("Ava Stone".into()),
        ..segment(Source::Them, 725_000, "Ship it.")
    };

    assert_eq!(transcript_line(&named), "[12:05] Ava Stone: Ship it.");
}

#[test]
fn includes_notes_title_and_transcript() {
    let messages = summary_messages(
        DEFAULT_INSTRUCTIONS,
        "Design sync",
        "- dark mode first",
        &[],
        "[0:01] Me: Hi",
    );

    assert_eq!(messages[0].role, "system");
    let user = &messages[1].content;
    assert!(user.contains("Meeting: Design sync"));
    assert!(user.contains("<notes>\n- dark mode first\n</notes>"));
    assert!(user.contains("<transcript>\n[0:01] Me: Hi\n</transcript>"));
}

#[test]
fn asks_for_the_vocabulary_spellings_only_when_there_are_terms() {
    let terms = ["Bluefin Ledger".to_owned(), "Corvina".to_owned()];

    let with_terms =
        &summary_messages(DEFAULT_INSTRUCTIONS, "Sync", "", &terms, "[0:01] Me: Hi")[1].content;
    let part = &part_messages(1, 2, "", &terms, "[0:01] Me: Hi")[1].content;
    let combined =
        &combine_messages(DEFAULT_INSTRUCTIONS, "Sync", "", &terms, &["- a".into()])[1].content;
    let without =
        &summary_messages(DEFAULT_INSTRUCTIONS, "Sync", "", &[], "[0:01] Me: Hi")[1].content;

    for content in [with_terms, part, combined] {
        assert!(content.contains("exactly as written here"), "{content}");
        assert!(content.contains("Bluefin Ledger, Corvina."), "{content}");
    }
    assert!(!without.contains("exactly as written"));
}

#[test]
fn keeps_small_talk_at_every_stage() {
    for prompt in [DEFAULT_INSTRUCTIONS, PART_SYSTEM] {
        assert!(prompt.contains("outside work"), "{prompt}");
        assert!(!prompt.to_lowercase().contains("small talk"), "{prompt}");
    }
}

#[test]
fn adds_the_reading_rules_after_custom_or_default_instructions() {
    let custom = "  List decisions only.\n";
    let messages = [
        summary_messages(custom, "Sync", "", &[], "[0:01] Me: Hi"),
        combine_messages(custom, "Sync", "", &[], &["- a".into()]),
    ];
    for messages in &messages {
        assert_eq!(
            messages[0].content,
            format!("List decisions only.\n{READING_RULES}")
        );
    }

    let default = &summary_messages(DEFAULT_INSTRUCTIONS, "Sync", "", &[], "")[0].content;
    assert_eq!(*default, format!("{DEFAULT_INSTRUCTIONS}\n{READING_RULES}"));
}

#[test]
fn continues_the_default_list_with_the_rules_instead_of_a_new_section() {
    let system = &summary_messages(DEFAULT_INSTRUCTIONS, "Sync", "", &[], "")[0].content;

    assert!(
            system.contains(
                "unless someone says the earlier point was wrong.\n- The transcript comes from speech recognition"
            ),
            "{system}"
        );
    assert!(DEFAULT_INSTRUCTIONS.ends_with('.'));
    assert!(READING_RULES.starts_with("- "));
}

#[test]
fn keeps_the_input_rules_out_of_the_replaceable_instructions() {
    for rule in [
        "\"Me\" is the note-taker",
        "Meeting Participants",
        "always use the notes' spelling",
        "Never invent",
        "A task is yours only when",
        "plain Markdown",
        "no preamble",
    ] {
        assert!(READING_RULES.contains(rule), "{rule}");
        assert!(!DEFAULT_INSTRUCTIONS.contains(rule), "{rule}");
    }
}

#[test]
fn says_when_there_are_no_notes() {
    let user =
        &summary_messages(DEFAULT_INSTRUCTIONS, "Sync", "  \n", &[], "[0:01] Me: Hi")[1].content;

    assert!(user.contains("didn't write any notes"));
    assert!(!user.contains("<notes>"));
}

#[test]
fn combines_condensed_parts_in_order() {
    let user = &combine_messages(
        DEFAULT_INSTRUCTIONS,
        "Sync",
        "",
        &[],
        &["- a".into(), "- b".into()],
    )[1]
    .content;

    assert!(user.contains("Part 1:\n- a\n\nPart 2:\n- b"));
}

#[test]
fn asks_for_next_steps_with_the_notes_and_what_they_came_from() {
    let single = next_steps_messages("  ## Notes\n- a\n", "[0:01] Me: Hi", false);
    let condensed = next_steps_messages("## Notes\n- a", &condensed(&["- b".into()]), true);

    assert!(single[0].content.starts_with("You list the tasks"));
    assert_eq!(
        single[1].content,
        "Meeting notes:\n<notes>\n## Notes\n- a\n</notes>\n\nTranscript:\n<transcript>\n[0:01] Me: Hi\n</transcript>"
    );
    assert!(
        condensed[1]
            .content
            .ends_with("condensed in order:\n<transcript>\nPart 1:\n- b\n</transcript>"),
        "{}",
        condensed[1].content
    );
}

#[test]
fn splits_lines_into_windows_within_budget() {
    let lines: Vec<String> = (0..10).map(|i| format!("line {i}")).collect();

    let windows = windows(&lines, &[2; 10], 9);

    assert_eq!(windows.len(), 4);
    assert_eq!(windows[0], "line 0\nline 1\nline 2");
    assert_eq!(windows[3], "line 9");
}

#[test]
fn gives_an_oversized_line_its_own_window() {
    let lines = vec!["short".to_string(), "huge".to_string(), "short".to_string()];

    let windows = windows(&lines, &[1, 50, 1], 5);

    assert_eq!(windows, vec!["short", "huge", "short"]);
}

#[test]
fn gives_each_part_the_notes_when_there_are_any() {
    let with_notes = &part_messages(1, 3, "- budget\n- move date", &[], "[0:01] Me: Hi")[1].content;
    let without = &part_messages(1, 3, "  \n", &[], "[0:01] Me: Hi")[1].content;

    assert!(
        with_notes.contains("<notes>\n- budget\n- move date\n</notes>\n\nPart 1 of 3"),
        "{with_notes}"
    );
    assert!(!without.contains("<notes>"), "{without}");
}
