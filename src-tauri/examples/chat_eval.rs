#[path = "eval/fixture.rs"]
mod fixture;
#[path = "chat_eval/options.rs"]
mod options;
#[path = "chat_eval/recorder.rs"]
mod recorder;
#[path = "chat_eval/report.rs"]
mod report;

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use earshot_lib::chat::answer::{Answer, Ask, answer};
use earshot_lib::chat::passages::passages;
use earshot_lib::llm::generator::Generator;
use earshot_lib::llm::llama::LlamaGenerator;
use earshot_lib::store::{ChatMessage, ChatRole, Citation, DEFAULT_TITLE};
use fixture::{Line, contains_any};
use options::{Options, options};
use recorder::Recorder;
use report::{print_markdown, print_total};
use serde::{Deserialize, Serialize};

const REFUSAL: &str = "doesn't seem to cover|does not seem to cover";

#[derive(Deserialize)]
struct Meeting {
    title: Option<String>,
    notes: String,
    segments: Vec<fixture::Segment>,
    #[serde(default)]
    questions: Vec<Question>,
}

#[derive(Deserialize)]
struct Question {
    ask: String,
    #[serde(default = "answerable")]
    answerable: bool,
    #[serde(default)]
    expect: Vec<String>,
    #[serde(default)]
    forbid: Vec<String>,
    #[serde(default)]
    cite: Vec<usize>,
    #[serde(default)]
    cite_notes: Vec<String>,
    #[serde(default)]
    history: Vec<(String, String)>,
}

fn answerable() -> bool {
    true
}

#[derive(Serialize)]
struct Outcome {
    model: String,
    fixture: String,
    question: String,
    pad_minutes: u64,
    noisy: bool,
    load_seconds: f64,
    context_size: usize,
    sources_total: usize,
    sources_sent: usize,
    first_text_seconds: Option<f64>,
    total_seconds: f64,
    output_tokens: usize,
    answerable: bool,
    refused: bool,
    found: usize,
    expected: usize,
    missing: Vec<String>,
    forbidden: Vec<String>,
    cited: usize,
    cited_right: usize,
    cited_wrong: Vec<String>,
    answer: String,
}

impl Outcome {
    fn correct_refusal(&self) -> bool {
        !self.answerable && self.refused
    }

    fn wrong_refusal(&self) -> bool {
        self.answerable && self.refused
    }
}

fn main() {
    let options = options();
    let (mut generator, load_seconds) = fixture::load(&options.model, options.context);
    let model = fixture::file_name(&options.model);
    if !options.json {
        println!("# {model}\n\ncontext: {}\n", generator.context_size());
        if options.noisy || options.pad_minutes > 0 {
            println!(
                "transcripts: {}padded with {} minutes\n",
                if options.noisy { "noisy, " } else { "" },
                options.pad_minutes
            );
        }
    }
    let mut outcomes = Vec::new();
    for path in &options.meetings {
        for mut outcome in evaluate(&mut generator, path, &options) {
            outcome.model = model.clone();
            outcome.load_seconds = load_seconds;
            if options.json {
                println!("{}", serde_json::to_string(&outcome).expect("serializable"));
            } else {
                print_markdown(&outcome);
            }
            outcomes.push(outcome);
        }
    }
    if !options.json {
        print_total(&outcomes);
    }
}

fn evaluate(generator: &mut LlamaGenerator, path: &Path, options: &Options) -> Vec<Outcome> {
    let meeting: Meeting =
        serde_json::from_str(&std::fs::read_to_string(path).expect("unreadable fixture"))
            .expect("fixture isn't a meeting");
    assert!(
        !meeting.questions.is_empty(),
        "{} has no questions",
        path.display()
    );
    let lines = fixture::prepared(&meeting.segments, options.pad_minutes, options.noisy);
    let segments = fixture::transcript(&lines);
    let title = meeting.title.as_deref().unwrap_or(DEFAULT_TITLE);
    let sources_total = passages(&meeting.notes).len() + segments.len();
    meeting
        .questions
        .iter()
        .map(|question| {
            let history = history(&question.history);
            let ask = Ask {
                title,
                notes_markdown: &meeting.notes,
                segments: &segments,
                terms: &options.terms,
                history: &history,
                question: &question.ask,
            };
            let mut recorder = Recorder {
                inner: generator,
                last: Vec::new(),
            };
            let started = Instant::now();
            let mut first_text = None;
            let reply = answer(&mut recorder, &ask, &AtomicBool::new(false), &mut |_| {
                first_text.get_or_insert_with(|| started.elapsed());
            })
            .expect("answer failed");
            let elapsed = started.elapsed();
            let sources_sent = recorder.sources_sent();
            let mut outcome = score(question, &reply, &lines);
            outcome.fixture = fixture::file_name(path);
            outcome.pad_minutes = options.pad_minutes;
            outcome.noisy = options.noisy;
            outcome.context_size = generator.context_size();
            outcome.sources_total = sources_total;
            outcome.sources_sent = sources_sent;
            outcome.first_text_seconds = first_text.map(|d| d.as_secs_f64());
            outcome.total_seconds = elapsed.as_secs_f64();
            outcome.output_tokens = generator
                .count_tokens(&reply.markdown)
                .expect("couldn't count the answer");
            outcome
        })
        .collect()
}

fn history(pairs: &[(String, String)]) -> Vec<ChatMessage> {
    let message = |role, body: &str| ChatMessage {
        id: 0,
        meeting_id: 1,
        role,
        body_markdown: body.to_owned(),
        sources: Vec::new(),
        model_id: None,
        created_at: 0,
    };
    pairs
        .iter()
        .flat_map(|(question, answer)| {
            [
                message(ChatRole::User, question),
                message(ChatRole::Assistant, answer),
            ]
        })
        .collect()
}

fn score(question: &Question, reply: &Answer, lines: &[Line]) -> Outcome {
    let text = &reply.markdown;
    let missing: Vec<String> = question
        .expect
        .iter()
        .filter(|e| !contains_any(text, e))
        .cloned()
        .collect();
    let forbidden = question
        .forbid
        .iter()
        .filter(|f| contains_any(text, f))
        .cloned()
        .collect();
    let cited_wrong: Vec<String> = reply
        .sources
        .iter()
        .filter(|source| !supports(question, source, lines))
        .map(|source| describe(source, lines))
        .collect();
    Outcome {
        model: String::new(),
        fixture: String::new(),
        question: question.ask.clone(),
        pad_minutes: 0,
        noisy: false,
        load_seconds: 0.0,
        context_size: 0,
        sources_total: 0,
        sources_sent: 0,
        first_text_seconds: None,
        total_seconds: 0.0,
        output_tokens: 0,
        answerable: question.answerable,
        refused: contains_any(&text.replace('’', "'"), REFUSAL),
        found: question.expect.len() - missing.len(),
        expected: question.expect.len(),
        missing,
        forbidden,
        cited: reply.sources.len(),
        cited_right: reply.sources.len() - cited_wrong.len(),
        cited_wrong,
        answer: text.clone(),
    }
}

fn supports(question: &Question, source: &Citation, lines: &[Line]) -> bool {
    match source {
        Citation::Transcript { segment_id, .. } => lines[*segment_id as usize]
            .origin
            .is_some_and(|origin| question.cite.contains(&origin)),
        Citation::Notes { text, .. } => question.cite_notes.iter().any(|n| contains_any(text, n)),
    }
}

fn describe(source: &Citation, lines: &[Line]) -> String {
    match source {
        Citation::Transcript { segment_id, .. } => {
            let line = &lines[*segment_id as usize];
            let origin = line
                .origin
                .map_or_else(|| "added".to_owned(), |o| format!("line {o}"));
            format!("{} ({origin}): {}", source.label(), line.text)
        }
        Citation::Notes { text, .. } => format!("{} (notes): {text}", source.label()),
    }
}

#[cfg(test)]
#[path = "chat_eval/tests.rs"]
mod tests;
