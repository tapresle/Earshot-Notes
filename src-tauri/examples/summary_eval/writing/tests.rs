use std::collections::VecDeque;

use earshot_lib::llm::generator::GenerateError;
use earshot_lib::llm::template::Message;
use earshot_lib::store::{Source, TranscriptSegment};
use earshot_lib::summarize::prompt::DEFAULT_INSTRUCTIONS;

use super::*;

const CONTEXT: usize = 4096;
const NOTES: &str = "## Notes\n- Lisbon\n\n## Next steps\n- Book the room (Priya)";
const NOTES_WITHOUT_NEXT_STEPS: &str = "## Notes\n- Lisbon";

struct ScriptedModel {
    replies: VecDeque<String>,
}

impl ScriptedModel {
    fn new(replies: &[&str]) -> Self {
        Self {
            replies: replies.iter().map(|reply| reply.to_string()).collect(),
        }
    }
}

impl Generator for ScriptedModel {
    fn context_size(&self) -> usize {
        CONTEXT
    }

    fn prompt_tokens(&mut self, messages: &[Message]) -> Result<usize, GenerateError> {
        Ok(messages
            .iter()
            .map(|message| message.content.split_whitespace().count())
            .sum())
    }

    fn count_tokens(&mut self, text: &str) -> Result<usize, GenerateError> {
        Ok(text.split_whitespace().count())
    }

    fn generate(
        &mut self,
        _messages: &[Message],
        _max_tokens: usize,
        _cancel: &AtomicBool,
        on_text: &mut dyn FnMut(&str),
    ) -> Result<String, GenerateError> {
        let reply = self.replies.pop_front().expect("one call too many");
        on_text(&reply);
        Ok(reply)
    }
}

fn meeting(lines: i64) -> Vec<TranscriptSegment> {
    (0..lines)
        .map(|i| TranscriptSegment {
            id: i,
            meeting_id: 1,
            source: Source::Them,
            start_ms: i * 5000,
            end_ms: i * 5000 + 4000,
            text: vec!["word"; 30].join(" "),
            language: None,
            speaker: None,
            edited: false,
        })
        .collect()
}

fn write(lines: i64, replies: &[&str]) -> Written {
    let mut model = ScriptedModel::new(replies);
    let request = Request {
        title: "Offsite",
        notes_markdown: "",
        segments: &meeting(lines),
        terms: &[],
        instructions: DEFAULT_INSTRUCTIONS,
    };
    let written = write_notes(&mut model, &request);
    assert!(
        model.replies.is_empty(),
        "replies the summary never asked for: {:?}",
        model.replies
    );
    written
}

fn too_long_to_join(specific: &str) -> String {
    format!("- {specific}{}", " detail".repeat(1400))
}

#[test]
fn keeps_every_part_of_a_single_round() {
    let written = write(150, &["- Porto", "- Madrid", NOTES]);

    assert_eq!(written.parts, 2);
    assert_eq!(written.condensed, "- Porto\n- Madrid");
}

#[test]
fn leaves_out_the_notes_when_the_model_is_asked_for_missing_next_steps() {
    let written = write(
        150,
        &[
            "- Porto",
            "- Madrid",
            NOTES_WITHOUT_NEXT_STEPS,
            "- Book the room (Priya)",
        ],
    );

    assert!(written.notes.contains("Book the room"), "{}", written.notes);
    assert_eq!(written.condensed, "- Porto\n- Madrid");
}

#[test]
fn keeps_only_the_last_round_of_condensing() {
    let written = write(
        150,
        &[
            &too_long_to_join("Porto"),
            &too_long_to_join("Madrid"),
            "- Porto",
            NOTES,
        ],
    );

    assert_eq!(written.parts, 1);
    assert_eq!(written.condensed, "- Porto");
}

#[test]
fn keeps_only_the_last_round_when_next_steps_are_missing_too() {
    let written = write(
        150,
        &[
            &too_long_to_join("Porto"),
            &too_long_to_join("Madrid"),
            "- Porto",
            NOTES_WITHOUT_NEXT_STEPS,
            "None.",
        ],
    );

    assert_eq!(written.condensed, "- Porto");
}

#[test]
fn has_no_condensed_text_for_a_meeting_that_fits() {
    let written = write(3, &[NOTES_WITHOUT_NEXT_STEPS, "None."]);

    assert_eq!(written.parts, 0);
    assert_eq!(written.condensed, "");
}
