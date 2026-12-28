use super::*;
use crate::store::Source;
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

const MOST_PROMPTS_A_SUMMARY_MEASURES: usize = 100;

struct FakeModel {
    context: usize,
    prompts_measured: usize,
    calls: Vec<String>,
    systems: Vec<String>,
    notes: &'static str,
    tasks: &'static str,
    extra_words_by_call: Vec<usize>,
    cancelled_during_call: Option<usize>,
}

impl FakeModel {
    fn new(context: usize) -> Self {
        Self {
            context,
            prompts_measured: 0,
            calls: Vec::new(),
            systems: Vec::new(),
            notes: NOTES,
            tasks: "",
            extra_words_by_call: Vec::new(),
            cancelled_during_call: None,
        }
    }
}

impl Generator for FakeModel {
    fn context_size(&self) -> usize {
        self.context
    }

    fn prompt_tokens(&mut self, messages: &[Message]) -> Result<usize, GenerateError> {
        self.prompts_measured += 1;
        assert!(
            self.prompts_measured <= MOST_PROMPTS_A_SUMMARY_MEASURES,
            "the summary never ends"
        );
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
            let extra_words = self.extra_words_by_call.get(self.calls.len());
            format!(
                "- condensed part {}{}",
                self.calls.len() + 1,
                " detail".repeat(extra_words.copied().unwrap_or(0))
            )
        } else if messages[0].content.starts_with("You list the tasks") {
            self.tasks.to_string()
        } else {
            self.notes.to_string()
        };
        self.calls.push(user.clone());
        self.systems.push(messages[0].content.clone());
        if self.cancelled_during_call == Some(self.calls.len()) {
            cancel.store(true, Ordering::Relaxed);
            return Err(GenerateError::Cancelled);
        }
        for piece in reply.split_inclusive(' ') {
            on_text(piece);
        }
        Ok(reply)
    }
}

fn words(count: usize) -> String {
    vec!["word"; count].join(" ")
}

fn segments(count: usize, words_each: usize) -> Vec<TranscriptSegment> {
    (0..count)
        .map(|i| TranscriptSegment {
            id: i as i64,
            meeting_id: 1,
            source: if i % 2 == 0 { Source::Me } else { Source::Them },
            start_ms: i as i64 * 5000,
            end_ms: i as i64 * 5000 + 4000,
            text: words(words_each),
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

fn run_with(
    model: &mut FakeModel,
    segments: &[TranscriptSegment],
    notes: &str,
    instructions: &str,
) -> (Result<String, SummaryError>, Vec<Progress>, String) {
    let mut progress = Vec::new();
    let mut streamed = String::new();
    let request = Request {
        title: "Sync",
        notes_markdown: notes,
        segments,
        terms: &[],
        instructions,
    };
    let result = summarize(
        model,
        &request,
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
fn condenses_the_parts_again_until_they_fit_together() {
    let mut model = FakeModel::new(4096);
    model.extra_words_by_call = vec![1200, 1200];

    let (result, progress, _) = run(&mut model, &segments(150, 30), "- agenda");

    assert_eq!(result.unwrap(), NOTES);
    assert_eq!(
        progress,
        vec![
            Progress::Reading { part: 1, parts: 2 },
            Progress::Reading { part: 2, parts: 2 },
            Progress::Reading { part: 1, parts: 1 },
            Progress::Writing,
        ]
    );
    let second_round = &model.calls[2];
    assert!(second_round.contains("- condensed part 1 detail"));
    assert!(second_round.contains("- condensed part 2 detail"));
    let last = model.calls.last().unwrap();
    assert!(last.contains("Part 1:\n- condensed part 3"), "{last}");
    assert!(!last.contains("detail"), "{last}");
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
fn says_the_notes_are_too_long_without_calling_the_model_when_there_is_no_transcript() {
    let mut model = FakeModel::new(4096);

    let (result, progress, streamed) = run(&mut model, &[], &words(2600));

    assert!(
        matches!(result, Err(SummaryError::NotesTooLong)),
        "{result:?}"
    );
    assert_eq!(model.calls.len(), 0);
    assert_eq!(progress, vec![]);
    assert_eq!(streamed, "");
}

#[test]
fn says_the_notes_are_too_long_before_it_condenses_a_transcript() {
    let mut model = FakeModel::new(4096);

    let (result, _, _) = run(&mut model, &segments(150, 30), &words(2600));

    assert!(
        matches!(result, Err(SummaryError::NotesTooLong)),
        "{result:?}"
    );
    assert_eq!(model.calls.len(), 0);
}

#[test]
fn says_the_notes_are_too_long_when_one_piece_stops_getting_shorter() {
    let mut model = FakeModel::new(4096);
    model.extra_words_by_call = vec![450; MOST_PROMPTS_A_SUMMARY_MEASURES];

    let (result, progress, streamed) = run(&mut model, &segments(1, 500), &words(2000));

    assert!(
        matches!(result, Err(SummaryError::NotesTooLong)),
        "{result:?}"
    );
    assert_eq!(progress, vec![Progress::Reading { part: 1, parts: 1 }; 2]);
    assert_eq!(streamed, "");
}

#[test]
fn condenses_one_piece_again_while_it_gets_shorter() {
    let mut model = FakeModel::new(4096);
    model.extra_words_by_call = vec![450, 400, 100];

    let (result, progress, _) = run(&mut model, &segments(1, 500), &words(2000));

    assert_eq!(result.unwrap(), NOTES);
    assert_eq!(
        progress,
        vec![
            Progress::Reading { part: 1, parts: 1 },
            Progress::Reading { part: 1, parts: 1 },
            Progress::Reading { part: 1, parts: 1 },
            Progress::Writing,
        ]
    );
}

#[test]
fn says_the_notes_are_too_long_when_they_leave_no_room_to_join_parts() {
    let mut model = FakeModel::new(4096);
    model.extra_words_by_call = vec![500, 500];

    let (result, _, _) = run_with(
        &mut model,
        &segments(20, 50),
        &words(2650),
        "List decisions only.",
    );

    assert!(
        matches!(result, Err(SummaryError::NotesTooLong)),
        "{result:?}"
    );
    assert_eq!(model.calls.len(), 2);
}

#[test]
fn does_not_blame_the_notes_when_one_piece_is_too_long_without_them() {
    let mut model = FakeModel::new(4096);
    model.extra_words_by_call = vec![450; MOST_PROMPTS_A_SUMMARY_MEASURES];

    let (result, _, _) = run_with(&mut model, &segments(1, 500), "- agenda", &words(2500));

    assert!(
        matches!(
            result,
            Err(SummaryError::Generate(GenerateError::ContextTooSmall))
        ),
        "{result:?}"
    );
    assert_eq!(model.calls.len(), 2);
}

#[test]
fn does_not_blame_the_notes_when_the_instructions_alone_are_too_long() {
    let mut model = FakeModel::new(4096);

    let (result, _, _) = run_with(&mut model, &[], "- agenda", &words(3000));

    assert!(
        matches!(
            result,
            Err(SummaryError::Generate(GenerateError::ContextTooSmall))
        ),
        "{result:?}"
    );
    assert_eq!(model.calls.len(), 0);
}

#[test]
fn tells_you_what_to_do_when_your_notes_are_too_long() {
    assert_eq!(
        SummaryError::NotesTooLong.to_string(),
        "your notes are too long for this model. Shorten them, or choose a model with a larger context, then try again"
    );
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
fn stops_when_cancelled_in_any_round_of_condensing() {
    for round in 1..=3 {
        let mut model = FakeModel::new(4096);
        model.extra_words_by_call = vec![450, 400, 350, 300];
        model.cancelled_during_call = Some(round);

        let (result, progress, streamed) = run(&mut model, &segments(1, 500), &words(2100));

        assert!(
            matches!(
                result,
                Err(SummaryError::Generate(GenerateError::Cancelled))
            ),
            "{result:?}"
        );
        assert_eq!(model.calls.len(), round);
        assert_eq!(
            progress,
            vec![Progress::Reading { part: 1, parts: 1 }; round]
        );
        assert_eq!(streamed, "");
    }
}
