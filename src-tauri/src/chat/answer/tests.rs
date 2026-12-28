use super::*;
use crate::store::Source;
use std::sync::atomic::Ordering;

struct FakeModel {
    context: usize,
    reply: &'static str,
    prompts: Vec<Vec<Message>>,
    counting_fails: bool,
}

impl FakeModel {
    fn new(context: usize, reply: &'static str) -> Self {
        Self {
            context,
            reply,
            prompts: Vec::new(),
            counting_fails: false,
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
        if self.counting_fails {
            return Err(GenerateError::Model("cannot count".into()));
        }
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
        edited: false,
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
fn answers_opening_questions_from_the_start_without_a_topic_or_history() {
    let mut segments = vec![
        segment(0, "Hello everyone."),
        segment(1, "We'll ship on Friday."),
        segment(120, "The opening period has passed."),
    ];
    segments.extend(long_meeting().into_iter().map(|mut segment| {
        segment.start_ms += 6_600_000;
        segment.end_ms += 6_600_000;
        segment
    }));
    segments.push(segment(
        1520,
        "We changed our decision. Ship on Monday instead.",
    ));

    for question in [
        "What did we decide at the start?",
        "What did we decide at the beginning of the meeting?",
        "At the start of the call, what did we decide?",
        "At the start what did we decide?",
    ] {
        let mut model = FakeModel::new(1024, "Friday [S2].");
        let (result, _) = run(
            &mut model,
            &ask("- Final date: Monday", &segments, &[], question),
        );
        let answer = result.unwrap();
        let prompt = model.sent();
        assert!(prompt.contains("We'll ship on Friday."), "{question}");
        assert!(!prompt.contains("Monday"), "{question}");
        assert!(!prompt.contains("opening period"), "{question}");
        assert_eq!(
            answer.sources,
            [Citation::Transcript {
                label: "S2".into(),
                segment_id: 101,
                start_ms: 5000,
            }]
        );
    }
}

#[test]
fn answers_questions_about_one_relative_timeframe_without_history() {
    let segments = [
        segment(3, "The group approved Friday."),
        segment(720, "The group moved the launch to Saturday."),
        segment(1440, "The group finally agreed on Monday."),
    ];
    for (question, selected) in [
        ("What did we decide early in the meeting?", 0),
        ("What did we decide in the middle of the meeting?", 1),
        ("Around halfway through what did we decide?", 1),
        ("What did we decide near the end?", 2),
        ("Toward the end of the call, what did we decide?", 2),
        ("What did we decide initially in the meeting?", 0),
        ("Midway through the meeting, what did we decide?", 1),
        ("What did we decide finally in the meeting?", 2),
    ] {
        let mut model = FakeModel::new(1024, "The decision [S1].");
        let (result, _) = run(
            &mut model,
            &ask("- date to be set", &segments, &[], question),
        );
        let prompt = model.sent();
        for (i, segment) in segments.iter().enumerate() {
            assert_eq!(prompt.contains(&segment.text), i == selected, "{question}");
        }
        assert!(!prompt.contains("date to be set"));
        assert_eq!(
            result.unwrap().sources,
            [Citation::Transcript {
                label: "S1".into(),
                segment_id: segments[selected].id,
                start_ms: segments[selected].start_ms,
            }]
        );
    }
}

#[test]
fn middle_question_refuses_instead_of_using_transcript_outside_its_window() {
    let segments = [
        segment(3, "Ship Friday."),
        segment(1440, "Ship Monday instead."),
    ];
    let mut model = FakeModel::new(1024, "Friday [S1].");
    let (result, _) = run(
        &mut model,
        &ask(
            "- Launch Friday",
            &segments,
            &[],
            "What did we decide in the middle?",
        ),
    );
    assert_eq!(result.unwrap().markdown, NOT_COVERED);
    assert!(model.prompts.is_empty());
}

#[test]
fn closing_question_keeps_the_latest_transcript_under_a_tight_budget() {
    let mut segments = long_meeting();
    segments.last_mut().unwrap().text = "The final decision is to ship Monday.".into();
    let mut model = FakeModel::new(640, "Monday.");
    let (result, _) = run(
        &mut model,
        &ask("", &segments, &[], "What did we decide at the end?"),
    );
    assert_eq!(result.unwrap().markdown, "Monday.");
    let prompt = model.sent();
    assert!(prompt.contains("The final decision is to ship Monday."));
    assert!(!prompt.contains("The launch moves to May 4"));
    let messages = model.prompts[0].clone();
    let tokens = model.prompt_tokens(&messages).unwrap();
    assert!(tokens + answer_tokens(model.context) + MARGIN_TOKENS <= model.context);
}

#[test]
fn period_filter_includes_a_line_that_spans_its_start_boundary() {
    let mut crossing = segment(269, "The final decision is Monday.");
    crossing.end_ms = 1_356_000;
    let segments = [
        segment(0, "The tentative plan was Friday."),
        crossing,
        segment(360, "Thanks everyone."),
    ];
    let mut model = FakeModel::new(1024, "Monday [S1].");
    let (result, _) = run(
        &mut model,
        &ask("", &segments, &[], "What did we decide near the end?"),
    );
    assert!(model.sent().contains("The final decision is Monday."));
    assert!(!model.sent().contains("Friday"));
    assert_eq!(result.unwrap().sources.len(), 1);
}

#[test]
fn a_long_line_does_not_block_smaller_lines_in_the_same_timeframe() {
    let mut segments = long_meeting();
    segments[198].text = "The final decision is to ship Monday.".into();
    segments[199].text = "farewell ".repeat(500);
    let mut model = FakeModel::new(640, "Monday.");
    let (result, _) = run(
        &mut model,
        &ask("", &segments, &[], "What did we decide at the end?"),
    );
    assert_eq!(result.unwrap().markdown, "Monday.");
    assert!(
        model
            .sent()
            .contains("The final decision is to ship Monday.")
    );
    assert!(!model.sent().contains("farewell farewell"));
}

#[test]
fn opening_question_does_not_use_the_end_of_a_short_meeting() {
    let segments = [
        segment(0, "Let's get started."),
        segment(3, "We'll ship on Friday."),
        segment(96, "We changed our decision. Ship on Monday instead."),
    ];
    let mut model = FakeModel::new(1024, "Friday [S2].");
    let (result, _) = run(
        &mut model,
        &ask("", &segments, &[], "What did we decide at the start?"),
    );
    assert_eq!(result.unwrap().markdown, "Friday [S2].");
    assert!(model.sent().contains("We'll ship on Friday."));
    assert!(!model.sent().contains("Monday"));
}

#[test]
fn opening_question_keeps_the_earliest_transcript_that_fits() {
    let segments = long_meeting();
    let mut model = FakeModel::new(768, "Opening [S1].");
    let (result, _) = run(
        &mut model,
        &ask("", &segments, &[], "What did we talk about at the start?"),
    );
    assert_eq!(result.unwrap().sources.len(), 1);
    let prompt = model.sent();
    let lines = prompt.lines().filter(|line| line.starts_with("[S")).count();
    assert!((2..120).contains(&lines), "{lines}");
    assert!(prompt.contains("[S1] [0:00]"));
    let messages = model.prompts[0].clone();
    let tokens = model.prompt_tokens(&messages).unwrap();
    assert!(tokens + answer_tokens(model.context) + MARGIN_TOKENS <= model.context);
}

#[test]
fn opening_question_refuses_when_only_later_sources_are_available() {
    let segments = [segment(
        1440,
        "At the start of the rollout, set it to Monday.",
    )];
    let mut model = FakeModel::new(1024, "Monday [S1].");
    let (result, _) = run(
        &mut model,
        &ask(
            "- Date: Monday",
            &segments,
            &[],
            "What did we decide at the start?",
        ),
    );
    assert_eq!(result.unwrap().markdown, NOT_COVERED);
    assert!(model.prompts.is_empty());
}

#[test]
fn keeps_normal_search_for_the_start_of_a_topic_or_multiple_times() {
    let segments = long_meeting();
    for question in [
        "What happened at the start of the launch?",
        "What happened to the launch at the end and at the start?",
        "What happened to the launch at the start, and what happened after?",
        "At the start, what did we decide about the launch, and what changed later?",
        "What happened to the launch at the start and in the middle?",
        "What happened to the launch in the middle of the rollout?",
        "What happened to the launch halfway through the rollout?",
        "What did we decide at the start of the launch and at the end of the meeting?",
    ] {
        let mut model = FakeModel::new(1024, "May 4 [S2].");
        let (result, _) = run(&mut model, &ask("", &segments, &[], question));
        assert_eq!(result.unwrap().sources.len(), 1);
        assert!(
            model.sent().contains("The launch moves to May 4"),
            "{question}"
        );
    }
}

fn short_meeting_with_a_reversal() -> [TranscriptSegment; 4] {
    [
        segment(3, "We approve Friday."),
        segment(100, "The save button in the middle of the page is broken."),
        segment(700, "Pricing goes up ten percent, says Priyanka."),
        segment(1440, "We reversed it. Ship Monday."),
    ]
}

#[test]
fn keeps_the_notes_for_a_notes_question_with_a_time_phrase() {
    let short = short_meeting_with_a_reversal();
    let long = long_meeting();
    for question in [
        "What did I write in my notes at the start?",
        "What was on my list at the start?",
        "What did I jot down near the end?",
    ] {
        for (segments, context) in [(&short[..], 8192), (&long[..], 1024)] {
            let mut model = FakeModel::new(context, "Budget [N1].");
            let (result, _) = run(&mut model, &ask("- budget", segments, &[], question));
            assert!(model.sent().contains("budget"), "{question}");
            assert_eq!(result.unwrap().sources.len(), 1, "{question}");
        }
    }
}

#[test]
fn sends_a_short_meeting_whole_when_a_time_phrase_does_not_name_a_period() {
    let segments = short_meeting_with_a_reversal();
    for question in [
        "What did I write in my notes at the start?",
        "Finally, what did Priyanka say in the meeting about pricing?",
        "What did we decide at the start that we later reversed?",
        "What did they say about the button in the middle?",
    ] {
        let mut model = FakeModel::new(8192, "Yes [S1].");
        let (result, _) = run(&mut model, &ask("- budget", &segments, &[], question));
        result.unwrap();
        for segment in &segments {
            assert!(model.sent().contains(&segment.text), "{question}");
        }
        assert!(model.sent().contains("budget"), "{question}");
    }
}

#[test]
fn sends_only_the_period_of_a_short_meeting_for_a_clear_time_question() {
    let segments = short_meeting_with_a_reversal();
    let mut model = FakeModel::new(8192, "Friday [S1].");
    let (result, _) = run(
        &mut model,
        &ask(
            "- budget",
            &segments,
            &[],
            "What did we decide at the start?",
        ),
    );
    result.unwrap();
    assert!(model.sent().contains("We approve Friday."));
    assert!(!model.sent().contains("Ship Monday"));
    assert!(!model.sent().contains("budget"));
}

#[test]
fn uses_the_named_period_of_a_long_meeting_when_the_search_finds_nothing() {
    let mut segments = long_meeting();
    segments[199].text = "Priya: the final decision is to ship Monday.".into();
    let mut model = FakeModel::new(1024, "Ship Monday [S1].");
    segments[60].text = "We need this by the end of the month.".into();
    segments[90].text = "That came from the old plan.".into();
    let question = "Which action items came up at the end?";
    let (result, _) = run(&mut model, &ask("- budget", &segments, &[], question));
    result.unwrap();
    assert!(model.sent().contains("ship Monday"));
    assert!(!model.sent().contains("The launch moves to May 4"));
    assert!(!model.sent().contains("end of the month"));
    assert!(!model.sent().contains("old plan"));
    let messages = model.prompts[0].clone();
    let tokens = model.prompt_tokens(&messages).unwrap();
    assert!(tokens + answer_tokens(model.context) + MARGIN_TOKENS <= model.context);
}

#[test]
fn prefers_search_results_to_the_named_period_for_a_topic() {
    let segments = long_meeting();
    let mut model = FakeModel::new(1024, "May 4 [S2].");
    let question = "What was said about the launch at the end?";
    let (result, _) = run(&mut model, &ask("", &segments, &[], question));
    result.unwrap();
    assert!(model.sent().contains("The launch moves to May 4"));
}

#[test]
fn sends_the_shipping_line_and_not_the_notes_for_a_question_that_says_not() {
    let mut segments = long_meeting();
    segments[50].text = "Lunch is not here yet.".into();
    segments[150].text = "The tests failed, so we could not ship.".into();
    let mut model = FakeModel::new(1024, "The tests failed [S2].");
    let (result, _) = run(
        &mut model,
        &ask("- budget", &segments, &[], "Why did we not ship?"),
    );
    result.unwrap();
    assert!(model.sent().contains("so we could not ship"));
    assert!(!model.sent().contains("Lunch is not here"));
    assert!(!model.sent().contains("budget"));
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
fn retrieves_transcript_evidence_for_a_follow_up_without_a_topic() {
    let segments = long_meeting();
    let history = [
        message(ChatRole::User, "When is the launch?"),
        message(ChatRole::Assistant, "May 4 [S2]."),
    ];
    for question in [
        "What are they asking?",
        "And why?",
        "Could you explain that?",
    ] {
        let mut model = FakeModel::new(1024, "QA needs a week [S2].");
        let (result, _) = run(&mut model, &ask("", &segments, &history, question));

        let prompt = model.sent();
        assert!(prompt.contains("The launch moves to May 4 because QA needs a week."));
        assert_eq!(result.unwrap().sources.len(), 1);
    }
}

#[test]
fn does_not_use_history_for_a_pronoun_question_without_a_topic_word() {
    let segments = long_meeting();
    let history = [
        message(ChatRole::User, "When is the launch?"),
        message(ChatRole::Assistant, "May 4 [S2]."),
    ];
    let mut model = FakeModel::new(1024, "unused");
    let (result, _) = run(&mut model, &ask("", &segments, &history, "Who is he?"));

    assert_eq!(result.unwrap().markdown, NOT_COVERED);
    assert!(model.prompts.is_empty());
}

#[test]
fn does_not_use_history_to_answer_an_unmatched_new_topic() {
    let segments = long_meeting();
    let history = [
        message(ChatRole::User, "When is the launch?"),
        message(ChatRole::Assistant, "May 4 [S2]."),
    ];
    let mut model = FakeModel::new(1024, "unused");
    let (result, _) = run(
        &mut model,
        &ask("", &segments, &history, "What budget did they approve?"),
    );

    assert_eq!(result.unwrap().markdown, NOT_COVERED);
    assert!(model.prompts.is_empty());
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

#[test]
fn reports_a_failed_token_count_instead_of_saying_the_meeting_does_not_cover_it() {
    let segments = long_meeting();
    let mut model = FakeModel::new(600, "unused");
    model.counting_fails = true;

    let (result, streamed) = run(&mut model, &ask("", &segments, &[], "launch?"));

    assert!(matches!(result, Err(GenerateError::Model(_))), "{result:?}");
    assert_eq!(streamed, "");
}
