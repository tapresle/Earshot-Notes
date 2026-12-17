use super::*;
use crate::store::Source;
use std::sync::atomic::Ordering;

struct FakeModel {
    context: usize,
    reply: &'static str,
    prompts: Vec<Vec<Message>>,
}

impl FakeModel {
    fn new(context: usize, reply: &'static str) -> Self {
        Self {
            context,
            reply,
            prompts: Vec::new(),
        }
    }

    fn sent(&self) -> &str {
        assert_eq!(self.prompts.len(), 1, "one prompt");
        &self.prompts[0].last().unwrap().content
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
        _: usize,
        cancel: &AtomicBool,
        on_text: &mut dyn FnMut(&str),
    ) -> Result<String, GenerateError> {
        if cancel.load(Ordering::Relaxed) {
            return Err(GenerateError::Cancelled);
        }
        self.prompts.push(messages.to_vec());
        for piece in self.reply.split_inclusive(' ') {
            on_text(piece);
        }
        Ok(self.reply.to_owned())
    }
}

fn segment(i: i64, text: &str) -> TranscriptSegment {
    TranscriptSegment {
        id: 100 + i,
        meeting_id: 1,
        source: if i % 2 == 0 { Source::Me } else { Source::Them },
        start_ms: i * 5000,
        end_ms: i * 5000 + 4000,
        text: text.into(),
        language: None,
        speaker: None,
    }
}

fn message(role: ChatRole, body: &str) -> ChatMessage {
    ChatMessage {
        id: 0,
        meeting_id: 1,
        role,
        body_markdown: body.into(),
        sources: Vec::new(),
        model_id: None,
        created_at: 0,
    }
}

fn long_meeting() -> Vec<TranscriptSegment> {
    (0..200)
        .map(|i| {
            if i == 120 {
                segment(i, "The launch moves to May 4 because QA needs a week.")
            } else {
                segment(i, "Some routine status about nothing in particular today.")
            }
        })
        .collect()
}

fn ask<'a>(
    notes: &'a str,
    segments: &'a [TranscriptSegment],
    history: &'a [ChatMessage],
    question: &'a str,
) -> Ask<'a> {
    Ask {
        title: "Sync",
        notes_markdown: notes,
        segments,
        terms: &[],
        history,
        question,
    }
}

fn run(model: &mut FakeModel, ask: &Ask) -> (Result<Answer, GenerateError>, String) {
    let mut streamed = String::new();
    let result = answer(model, ask, &AtomicBool::new(false), &mut |t| {
        streamed.push_str(t)
    });
    (result, streamed)
}

#[test]
fn sends_a_meeting_that_fits_whole_and_keeps_only_sent_citations() {
    let segments = [segment(0, "Hello."), segment(1, "Ship it Friday.")];
    let mut model = FakeModel::new(8192, "Friday [S2, N1], says the plan [S9].");

    let (result, streamed) = run(
        &mut model,
        &ask("- Launch: Friday", &segments, &[], "When do we ship?"),
    );

    let answer = result.unwrap();
    assert_eq!(answer.markdown, "Friday [S2, N1], says the plan.");
    assert_eq!(
        answer.sources,
        [
            Citation::Transcript {
                label: "S2".into(),
                segment_id: 101,
                start_ms: 5000,
            },
            Citation::Notes {
                label: "N1".into(),
                text: "- Launch: Friday".into(),
            },
        ]
    );
    assert_eq!(streamed, "Friday [S2, N1], says the plan [S9].");
    let sent = model.sent();
    assert!(sent.contains("[N1] (My notes) - Launch: Friday\n[S1] [0:00] Me: Hello.\n[S2] [0:05] Meeting Participants: Ship it Friday."), "{sent}");
    assert!(sent.ends_with("Question: When do we ship?"), "{sent}");
}

#[test]
fn sends_only_the_matching_parts_of_a_long_meeting() {
    let segments = long_meeting();
    let mut model = FakeModel::new(1024, "May 4 [S2].");

    let (result, _) = run(&mut model, &ask("", &segments, &[], "When is the launch?"));

    let answer = result.unwrap();
    let sent = model.sent();
    assert_eq!(
        sent.lines().filter(|l| l.starts_with("[S")).count(),
        3,
        "{sent}"
    );
    assert!(
        sent.contains("[S2] [10:00] Me: The launch moves to May 4"),
        "{sent}"
    );
    assert_eq!(
        answer.sources,
        [Citation::Transcript {
            label: "S2".into(),
            segment_id: 220,
            start_ms: 600_000,
        }]
    );
}

#[test]
fn says_the_meeting_doesn_t_cover_it_without_asking_the_model() {
    let segments = long_meeting();
    let mut model = FakeModel::new(1024, "unused");

    let (result, streamed) = run(&mut model, &ask("", &segments, &[], "What's the budget?"));

    assert_eq!(
        result.unwrap(),
        Answer {
            markdown: NOT_COVERED.into(),
            sources: Vec::new(),
        }
    );
    assert_eq!(streamed, NOT_COVERED);
    assert!(model.prompts.is_empty());
}

#[test]
fn answers_from_notes_alone() {
    let mut model = FakeModel::new(8192, "Two roles [N2].");

    let (result, _) = run(
        &mut model,
        &ask(
            "- Launch: May 4\n- Hiring: two roles",
            &[],
            &[],
            "How many roles?",
        ),
    );

    let answer = result.unwrap();
    assert_eq!(
        answer.sources,
        [Citation::Notes {
            label: "N2".into(),
            text: "- Hiring: two roles".into(),
        }]
    );
}

#[test]
fn searches_notes_passage_by_passage_in_a_long_meeting() {
    let segments = long_meeting();
    let notes = "- Budget: $48,000 approved\n- Lunch: Thai\n- Parking: level 2";
    let mut model = FakeModel::new(1024, "$48,000 [N1].");

    let (result, _) = run(
        &mut model,
        &ask(notes, &segments, &[], "What budget was approved?"),
    );

    let sent = model.sent();
    assert!(
        sent.contains("[N1] (My notes) - Budget: $48,000 approved"),
        "{sent}"
    );
    assert!(!sent.contains("Lunch") && !sent.contains("[S1]"), "{sent}");
    assert_eq!(result.unwrap().sources.len(), 1);
}

#[test]
fn includes_recent_turns_without_their_citations() {
    let history = [
        message(ChatRole::User, "When is the launch?"),
        message(ChatRole::Assistant, "May 4 [S2]."),
        message(ChatRole::User, "Who owns it?"),
        message(ChatRole::Assistant, "Dana [S5, N1]."),
    ];
    let mut model = FakeModel::new(8192, "Friday.");

    run(
        &mut model,
        &ask("- x", &[segment(0, "hi")], &history, "And QA?"),
    )
    .0
    .unwrap();

    let contents: Vec<(&str, &str)> = model.prompts[0][1..4]
        .iter()
        .map(|m| (m.role, m.content.as_str()))
        .collect();
    assert_eq!(
        contents,
        [
            ("user", "When is the launch?"),
            ("assistant", "May 4."),
            ("user", "Who owns it?"),
        ]
    );
    assert_eq!(model.prompts[0][4].content, "Dana.");
}

#[test]
fn keeps_only_the_newest_turns_that_fit() {
    let long = "word ".repeat(150);
    let history = [
        message(ChatRole::User, "Oldest question?"),
        message(ChatRole::Assistant, &long),
        message(ChatRole::User, "Newest question?"),
        message(ChatRole::Assistant, "Short."),
    ];
    let mut model = FakeModel::new(1024, "Ok.");

    run(&mut model, &ask("- x", &[], &history, "x?")).0.unwrap();

    let roles: Vec<&str> = model.prompts[0].iter().map(|m| m.role).collect();
    assert_eq!(roles, ["system", "user", "assistant", "user"]);
    assert_eq!(model.prompts[0][1].content, "Newest question?");
}

#[test]
fn calls_the_note_taker_you() {
    let mut model = FakeModel::new(8192, "Me will send the strings [S1].");

    let (result, streamed) = run(
        &mut model,
        &ask(
            "",
            &[segment(0, "I'll send the strings.")],
            &[],
            "Who sends the strings?",
        ),
    );

    assert_eq!(result.unwrap().markdown, "You will send the strings [S1].");
    assert_eq!(streamed, "You will send the strings [S1].");
}

#[test]
fn stops_when_cancelled() {
    let mut model = FakeModel::new(8192, "unused");

    let result = answer(
        &mut model,
        &ask("- x", &[], &[], "x?"),
        &AtomicBool::new(true),
        &mut |_| {},
    );

    assert!(matches!(result, Err(GenerateError::Cancelled)));
}

#[test]
fn reports_a_context_too_small_for_any_source() {
    let segments = long_meeting();
    let mut model = FakeModel::new(300, "unused");

    let (result, _) = run(&mut model, &ask("", &segments, &[], "launch?"));

    assert!(
        matches!(result, Err(GenerateError::ContextTooSmall)),
        "{result:?}"
    );
}
