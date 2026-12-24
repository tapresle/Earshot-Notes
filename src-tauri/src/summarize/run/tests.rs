use super::*;
use crate::store::Source;
use crate::summarize::marked::MARKED_RULE;
use crate::summarize::prompt::{DEFAULT_INSTRUCTIONS, READING_RULES};
use std::sync::atomic::Ordering;

#[test]
fn scales_output_room_with_the_context() {
    assert_eq!((summary_tokens(8_192), part_tokens(8_192)), (2_048, 1_024));
    assert_eq!(
        (summary_tokens(16_384), part_tokens(16_384)),
        (4_096, 1_024)
    );
    assert_eq!(
        (summary_tokens(32_768), part_tokens(32_768)),
        (4_096, 1_024)
    );
    assert_eq!((summary_tokens(2_048), part_tokens(2_048)), (512, 256));
}

const NOTES: &str = "## Notes\n- done\n\n## Next steps\n- Ship it (Priya)";

struct FakeModel {
    context: usize,
    calls: Vec<String>,
    systems: Vec<String>,
    notes: &'static str,
    tasks: &'static str,
}

impl FakeModel {
    fn new(context: usize) -> Self {
        Self {
            context,
            calls: Vec::new(),
            systems: Vec::new(),
            notes: NOTES,
            tasks: "",
        }
    }
}

impl Generator for FakeModel {
    fn context_size(&self) -> usize {
        self.context
    }

    fn prompt_tokens(&mut self, messages: &[Message]) -> Result<usize, GenerateError> {
        Ok(messages
            .iter()
            .map(|m| m.content.split_whitespace().count() + 4)
            .sum())
    }

    fn count_tokens(&mut self, text: &str) -> Result<usize, GenerateError> {
        Ok(text.split_whitespace().count())
    }

    fn generate(
        &mut self,
        messages: &[Message],
        max_tokens: usize,
        cancel: &AtomicBool,
        on_text: &mut dyn FnMut(&str),
    ) -> Result<String, GenerateError> {
        if cancel.load(Ordering::Relaxed) {
            return Err(GenerateError::Cancelled);
        }
        if self.prompt_tokens(messages)? + max_tokens > self.context {
            return Err(GenerateError::ContextTooSmall);
        }
        let user = &messages[1].content;
        let reply = if user.contains(" of the transcript:\n<transcript>") {
            format!("- condensed part {}", self.calls.len() + 1)
        } else if messages[0].content.starts_with("You list the tasks") {
            self.tasks.to_string()
        } else {
            self.notes.to_string()
        };
        self.calls.push(user.clone());
        self.systems.push(messages[0].content.clone());
        for piece in reply.split_inclusive(' ') {
            on_text(piece);
        }
        Ok(reply)
    }
}

fn segments(count: usize, words_each: usize) -> Vec<TranscriptSegment> {
    (0..count)
        .map(|i| TranscriptSegment {
            id: i as i64,
            meeting_id: 1,
            source: if i % 2 == 0 { Source::Me } else { Source::Them },
            start_ms: i as i64 * 5000,
            end_ms: i as i64 * 5000 + 4000,
            text: vec!["word"; words_each].join(" "),
            language: None,
            speaker: None,
            edited: false,
        })
        .collect()
}

fn run(
    model: &mut FakeModel,
    segments: &[TranscriptSegment],
    notes: &str,
) -> (Result<String, SummaryError>, Vec<Progress>, String) {
    run_with(model, segments, notes, DEFAULT_INSTRUCTIONS)
}

fn run_marked(
    model: &mut FakeModel,
    segments: &[TranscriptSegment],
    marks: &[Mark],
    instructions: &str,
) -> (Result<String, SummaryError>, Vec<Progress>, String) {
    run_request(
        model,
        &Request {
            title: "Sync",
            notes_markdown: "- agenda",
            segments,
            marks,
            terms: &[],
            instructions,
        },
    )
}

fn run_with(
    model: &mut FakeModel,
    segments: &[TranscriptSegment],
    notes: &str,
    instructions: &str,
) -> (Result<String, SummaryError>, Vec<Progress>, String) {
    run_request(
        model,
        &Request {
            title: "Sync",
            notes_markdown: notes,
            segments,
            marks: &[],
            terms: &[],
            instructions,
        },
    )
}

fn run_request(
    model: &mut FakeModel,
    request: &Request,
) -> (Result<String, SummaryError>, Vec<Progress>, String) {
    let mut progress = Vec::new();
    let mut streamed = String::new();
    let result = summarize(
        model,
        request,
        &AtomicBool::new(false),
        &mut |p| progress.push(p),
        &mut |t| streamed.push_str(t),
    );
    (result, progress, streamed)
}

#[test]
fn summarizes_a_short_meeting_in_one_pass() {
    let mut model = FakeModel::new(8192);

    let (result, progress, streamed) = run(&mut model, &segments(10, 10), "- agenda");

    assert_eq!(result.unwrap(), NOTES);
    assert_eq!(progress, vec![Progress::Writing]);
    assert_eq!(streamed, NOTES);
    assert_eq!(model.calls.len(), 1);
}

#[test]
fn calls_the_note_taker_you_in_streamed_and_returned_notes() {
    let mut model = FakeModel::new(8192);
    model.notes = "## Next steps\n- Me will write the alert (Me)";

    let (result, _, streamed) = run(&mut model, &segments(10, 10), "");

    let expected = "## Next steps\n- You will write the alert (you)";
    assert_eq!(result.unwrap(), expected);
    assert_eq!(streamed, expected);
}

#[test]
fn condenses_a_long_meeting_in_parts_first() {
    let mut model = FakeModel::new(4096);

    let (result, progress, streamed) = run(&mut model, &segments(150, 30), "- agenda");

    assert_eq!(result.unwrap(), NOTES);
    let parts = progress.len() - 1;
    assert_eq!(parts, 2, "{progress:?}");
    assert_eq!(progress[0], Progress::Reading { part: 1, parts });
    assert_eq!(progress[parts], Progress::Writing);
    assert_eq!(streamed, NOTES);
    let last = model.calls.last().unwrap();
    assert!(last.contains("Part 1:\n- condensed part 1"), "{last}");
    assert!(last.contains("<notes>\n- agenda\n</notes>"), "{last}");
    let first = &model.calls[0];
    assert!(first.contains("<notes>\n- agenda\n</notes>"), "{first}");
}

#[test]
fn adds_next_steps_from_the_transcript_when_the_notes_leave_them_out() {
    let mut model = FakeModel::new(8192);
    model.notes = "## Notes\n- done";
    model.tasks = "- Write the alert (Me)\n- Book the room (Priya)";

    let (result, progress, streamed) = run(&mut model, &segments(10, 10), "");

    let expected =
        "## Notes\n- done\n\n## Next steps\n- Write the alert (you)\n- Book the room (Priya)";
    assert_eq!(result.unwrap(), expected);
    assert_eq!(streamed, expected);
    assert_eq!(progress, vec![Progress::Writing]);
    assert_eq!(model.calls.len(), 2);
    let tasks = &model.calls[1];
    assert!(
        tasks.contains("<notes>\n## Notes\n- done\n</notes>"),
        "{tasks}"
    );
    assert!(
        tasks.contains("Transcript:\n<transcript>\n[0:00] Me: word"),
        "{tasks}"
    );
}

#[test]
fn checks_next_steps_against_the_condensed_parts_of_a_long_meeting() {
    let mut model = FakeModel::new(4096);
    model.notes = "## Notes\n- done";
    model.tasks = "- Book the room (Priya)";

    let (result, _, _) = run(&mut model, &segments(150, 30), "");

    assert_eq!(
        result.unwrap(),
        "## Notes\n- done\n\n## Next steps\n- Book the room (Priya)"
    );
    let tasks = model.calls.last().unwrap();
    assert!(
        tasks.contains("condensed in order:\n<transcript>\nPart 1:\n- condensed part 1"),
        "{tasks}"
    );
    assert!(!tasks.contains("Me: word"), "{tasks}");
}

#[test]
fn puts_one_blank_line_before_added_next_steps() {
    for notes in [
        "## Notes\n- done",
        "## Notes\n- done\n",
        "## Notes\n- done\n\n",
    ] {
        let mut model = FakeModel::new(8192);
        model.notes = notes;
        model.tasks = "- Book the room (Priya)";

        let (result, _, streamed) = run(&mut model, &segments(10, 10), "");

        let expected = "## Notes\n- done\n\n## Next steps\n- Book the room (Priya)";
        assert_eq!(result.unwrap(), expected, "{notes:?}");
        assert_eq!(streamed, expected, "{notes:?}");
    }
}

#[test]
fn leaves_the_notes_alone_when_the_model_finds_no_tasks() {
    let mut model = FakeModel::new(8192);
    model.notes = "## Notes\n- done";
    model.tasks = "None.";

    let (result, _, streamed) = run(&mut model, &segments(10, 10), "");

    assert_eq!(result.unwrap(), "## Notes\n- done");
    assert_eq!(streamed, "## Notes\n- done");
    assert_eq!(model.calls.len(), 2);
}

#[test]
fn asks_for_next_steps_only_when_the_instructions_do() {
    let mut model = FakeModel::new(8192);
    model.notes = "## Notes\n- done";
    model.tasks = "- Book the room (Priya)";

    let (result, _, _) = run_with(&mut model, &segments(10, 10), "", "List decisions only.");

    assert_eq!(result.unwrap(), "## Notes\n- done");
    assert_eq!(model.calls.len(), 1);

    let mut model = FakeModel::new(8192);
    model.notes = "## Notes\n- done";
    model.tasks = "- Book the room (Priya)";
    let custom = "List decisions, then end with \"## Next steps\".";

    let (result, _, _) = run_with(&mut model, &segments(10, 10), "", custom);

    assert!(
        result
            .unwrap()
            .ends_with("## Next steps\n- Book the room (Priya)")
    );
    assert_eq!(model.calls.len(), 2);
}

#[test]
fn finds_a_next_steps_heading_at_any_level_or_case() {
    assert!(has_next_steps("## Notes\n- a\n\n### Next Steps\n- b"));
    assert!(has_next_steps("# next steps"));
    assert!(!has_next_steps("## Notes\n- Next steps are unclear"));
    assert!(!has_next_steps("## Next steps for the rollout"));
}

#[test]
fn keeps_only_the_task_bullets_from_the_reply() {
    let reply = "## Next steps\n*   Write the alert (you)\n- None\n\nHere are the tasks.\n  - Book the room (Priya).\n- ";

    assert_eq!(
        task_bullets(reply),
        vec!["- Write the alert (you)", "- Book the room (Priya)."]
    );
}

#[test]
fn writes_the_notes_with_custom_instructions_in_one_pass() {
    let mut model = FakeModel::new(8192);

    run_with(&mut model, &segments(10, 10), "", "List decisions only.")
        .0
        .unwrap();

    assert_eq!(
        model.systems,
        vec![format!("List decisions only.\n{READING_RULES}")]
    );
}

#[test]
fn writes_the_combined_notes_with_custom_instructions_but_condenses_as_always() {
    let mut model = FakeModel::new(4096);

    run_with(&mut model, &segments(150, 30), "", "List decisions only.")
        .0
        .unwrap();

    let (last, parts) = model.systems.split_last().unwrap();
    assert_eq!(*last, format!("List decisions only.\n{READING_RULES}"));
    assert_eq!(parts.len(), 2);
    for part in parts {
        assert!(!part.contains("List decisions only."), "{part}");
        assert!(part.starts_with("You condense one part"), "{part}");
    }
}

#[test]
fn summarizes_notes_alone_when_there_is_no_transcript() {
    let mut model = FakeModel::new(8192);

    let (result, _, _) = run(&mut model, &[], "- remember the budget");

    assert!(result.is_ok());
}

#[test]
fn refuses_when_there_is_nothing_to_summarize() {
    let mut model = FakeModel::new(8192);

    let (result, _, _) = run(&mut model, &[], "  ");

    assert!(matches!(result, Err(SummaryError::NothingToSummarize)));
}

#[test]
fn reports_a_context_too_small_to_make_progress() {
    let mut model = FakeModel::new(600);

    let (result, _, _) = run(&mut model, &segments(5, 400), "");

    assert!(
        matches!(
            result,
            Err(SummaryError::Generate(GenerateError::ContextTooSmall))
        ),
        "{result:?}"
    );
}

#[test]
fn stops_when_cancelled() {
    let mut model = FakeModel::new(8192);
    let request = Request {
        title: "Sync",
        notes_markdown: "- x",
        segments: &segments(3, 5),
        marks: &[],
        terms: &[],
        instructions: DEFAULT_INSTRUCTIONS,
    };

    let result = summarize(
        &mut model,
        &request,
        &AtomicBool::new(true),
        &mut |_| {},
        &mut |_| {},
    );

    assert!(matches!(
        result,
        Err(SummaryError::Generate(GenerateError::Cancelled))
    ));
}

#[test]
fn repeats_the_marked_lines_of_a_short_meeting_after_its_unchanged_prompt() {
    let (mut plain, mut marked) = (FakeModel::new(8192), FakeModel::new(8192));
    let segments = segments(3, 2);

    run_marked(&mut plain, &segments, &[], "List decisions only.")
        .0
        .unwrap();
    run_marked(
        &mut marked,
        &segments,
        &[Mark::at(1, 6_000)],
        "List decisions only.",
    )
    .0
    .unwrap();

    let block = marked.calls[0].strip_prefix(&plain.calls[0]).unwrap();
    assert!(
        block.ends_with(
            "<marked>\n[IMPORTANT] [0:00] Me: word word\n[IMPORTANT] [0:05] Meeting Participants: word word\n</marked>"
        ),
        "{block}"
    );
    assert_eq!(
        marked.systems[0],
        format!("List decisions only.\n{READING_RULES}\n{MARKED_RULE}")
    );
}

#[test]
fn a_mark_on_silence_changes_nothing() {
    let (mut plain, mut marked) = (FakeModel::new(8192), FakeModel::new(8192));
    let segments = segments(3, 5);

    run_marked(&mut plain, &segments, &[], DEFAULT_INSTRUCTIONS)
        .0
        .unwrap();
    run_marked(
        &mut marked,
        &segments,
        &[Mark::at(1, 600_000)],
        DEFAULT_INSTRUCTIONS,
    )
    .0
    .unwrap();

    assert_eq!(marked.calls, plain.calls);
    assert_eq!(marked.systems, plain.systems);
}

#[test]
fn sends_marked_lines_word_for_word_to_the_final_pass_of_a_long_meeting() {
    let (mut plain, mut marked) = (FakeModel::new(4096), FakeModel::new(4096));
    let mut segments = segments(150, 30);
    segments[100].text = "The deadline moved to May.".into();

    run_marked(&mut plain, &segments, &[], DEFAULT_INSTRUCTIONS)
        .0
        .unwrap();
    run_marked(
        &mut marked,
        &segments,
        &[Mark::at(1, 502_000)],
        DEFAULT_INSTRUCTIONS,
    )
    .0
    .unwrap();

    let (last, parts) = marked.calls.split_last().unwrap();
    assert_eq!(parts, &plain.calls[..parts.len()]);
    assert!(
        last.contains("[IMPORTANT] [8:20] Me: The deadline moved to May."),
        "{last}"
    );
    assert!(marked.systems.last().unwrap().ends_with(MARKED_RULE));
}

#[test]
fn keeps_the_lines_closest_to_the_clicks_when_the_marked_lines_are_too_long() {
    let mut model = FakeModel::new(4096);
    let segments = segments(150, 30);
    let marks: Vec<Mark> = (1..=20).map(|i| Mark::at(i, i * 35_000)).collect();

    let (result, _, _) = run_marked(&mut model, &segments, &marks, DEFAULT_INSTRUCTIONS);

    assert_eq!(result.unwrap(), NOTES);
    let last = model.calls.last().unwrap();
    let kept: Vec<&str> = last
        .lines()
        .filter(|line| line.starts_with("[IMPORTANT]"))
        .collect();
    let words: usize = kept
        .iter()
        .map(|line| line.split_whitespace().count())
        .sum();
    assert!(!kept.is_empty());
    assert!(words <= 4096 / 4, "{words} words");
    assert!(last.contains("[IMPORTANT] [0:35] "), "{last}");
    assert!(!last.contains("[IMPORTANT] [0:10] "), "{last}");
}

#[test]
fn a_full_final_pass_leaves_marked_lines_out_instead_of_failing() {
    let segments = segments(150, 30);
    let notes = vec!["note"; 1_300].join(" ");
    let summarize_with = |marks: &[Mark]| {
        let mut model = FakeModel::new(4096);
        run_request(
            &mut model,
            &Request {
                title: "Sync",
                notes_markdown: &notes,
                segments: &segments,
                marks,
                terms: &[],
                instructions: DEFAULT_INSTRUCTIONS,
            },
        )
        .0
    };
    assert_eq!(summarize_with(&[]).unwrap(), NOTES);

    let marks: Vec<Mark> = (1..=20).map(|i| Mark::at(i, i * 35_000)).collect();

    assert_eq!(summarize_with(&marks).unwrap(), NOTES);
}

#[test]
fn never_shows_the_label_in_streamed_or_returned_notes() {
    let mut model = FakeModel::new(8192);
    model.notes = "## Dates\n- [IMPORTANT] Me moved the deadline";
    model.tasks = "- [IMPORTANT] Tell the team (Me)";

    let (result, _, streamed) = run_marked(
        &mut model,
        &segments(10, 5),
        &[Mark::at(1, 6_000)],
        DEFAULT_INSTRUCTIONS,
    );

    let expected = "## Dates\n- You moved the deadline\n\n## Next steps\n- Tell the team (you)";
    assert_eq!(result.unwrap(), expected);
    assert_eq!(streamed, expected);
}

#[test]
fn keeps_the_text_of_a_label_in_a_meeting_without_marks() {
    let mut model = FakeModel::new(8192);
    model.notes = "## Next steps\n- Search for [IMPORTANT] in the logs (Priya)";

    let (result, _, streamed) = run(&mut model, &segments(10, 5), "");

    assert_eq!(result.unwrap(), model.notes);
    assert_eq!(streamed, model.notes);
}

#[test]
fn a_mark_never_makes_a_meeting_condense() {
    for count in 95..=110 {
        let segments = segments(count, 20);
        let (mut plain, mut marked) = (FakeModel::new(4096), FakeModel::new(4096));

        run_marked(&mut plain, &segments, &[], DEFAULT_INSTRUCTIONS)
            .0
            .unwrap();
        run_marked(
            &mut marked,
            &segments,
            &[Mark::at(1, 60_000)],
            DEFAULT_INSTRUCTIONS,
        )
        .0
        .unwrap();

        assert_eq!(marked.calls.len(), plain.calls.len(), "{count} lines");
    }
}

#[test]
fn finds_a_next_steps_section_whose_heading_has_the_label() {
    let mut model = FakeModel::new(8192);
    model.notes = "## [IMPORTANT] Next steps\n- Ship it (Priya)";
    model.tasks = "- Ship it (Priya)";

    let (result, _, streamed) = run_marked(
        &mut model,
        &segments(10, 5),
        &[Mark::at(1, 6_000)],
        DEFAULT_INSTRUCTIONS,
    );

    assert_eq!(result.unwrap(), "## Next steps\n- Ship it (Priya)");
    assert_eq!(streamed, "## Next steps\n- Ship it (Priya)");
}
