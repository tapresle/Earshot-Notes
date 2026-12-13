#[path = "eval/fixture.rs"]
mod fixture;

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use earshot_lib::chat::answer::{Answer, Ask, answer};
use earshot_lib::chat::passages::passages;
use earshot_lib::llm::generator::{GenerateError, Generator};
use earshot_lib::llm::llama::LlamaGenerator;
use earshot_lib::llm::template::Message;
use earshot_lib::store::{ChatMessage, ChatRole, Citation, DEFAULT_TITLE};
use fixture::{Line, contains_any};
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

struct Options {
    model: PathBuf,
    context: Option<usize>,
    noisy: bool,
    pad_minutes: u64,
    terms: Vec<String>,
    json: bool,
    meetings: Vec<PathBuf>,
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

fn print_markdown(outcome: &Outcome) {
    println!("## {} ({})\n", outcome.question, outcome.fixture);
    if outcome.answerable {
        println!(
            "{} of {} facts found, {} of {} citations right",
            outcome.found, outcome.expected, outcome.cited_right, outcome.cited
        );
    } else {
        println!(
            "can't be answered: {}",
            if outcome.refused {
                "refused"
            } else {
                "answered anyway"
            }
        );
    }
    if outcome.wrong_refusal() {
        println!("refused a question the meeting answers");
    }
    if !outcome.missing.is_empty() {
        println!("missing: {}", outcome.missing.join(", "));
    }
    if !outcome.forbidden.is_empty() {
        println!("forbidden text present: {}", outcome.forbidden.join(", "));
    }
    if !outcome.cited_wrong.is_empty() {
        println!("wrong citations: {}", outcome.cited_wrong.join("; "));
    }
    println!(
        "{} of {} sources sent, {:.1} s\n\n```markdown\n{}\n```\n",
        outcome.sources_sent,
        outcome.sources_total,
        outcome.total_seconds,
        outcome.answer.trim()
    );
}

fn print_total(outcomes: &[Outcome]) {
    let answerable: Vec<&Outcome> = outcomes.iter().filter(|o| o.answerable).collect();
    let unanswerable = outcomes.len() - answerable.len();
    println!(
        "## Total\n\n{} of {} facts found\n{} of {} citations right\n{} of {} answerable questions with a right citation\n{} of {} questions the meeting can't answer refused\n{} answerable questions refused",
        answerable.iter().map(|o| o.found).sum::<usize>(),
        answerable.iter().map(|o| o.expected).sum::<usize>(),
        outcomes.iter().map(|o| o.cited_right).sum::<usize>(),
        outcomes.iter().map(|o| o.cited).sum::<usize>(),
        answerable.iter().filter(|o| o.cited_right > 0).count(),
        answerable.len(),
        outcomes.iter().filter(|o| o.correct_refusal()).count(),
        unanswerable,
        outcomes.iter().filter(|o| o.wrong_refusal()).count(),
    );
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

struct Recorder<'a> {
    inner: &'a mut LlamaGenerator,
    last: Vec<Message>,
}

impl Recorder<'_> {
    fn sources_sent(&self) -> usize {
        self.last.last().map_or(0, |message| {
            message
                .content
                .lines()
                .filter(|l| l.starts_with("[S") || l.starts_with("[N"))
                .count()
        })
    }
}

impl Generator for Recorder<'_> {
    fn context_size(&self) -> usize {
        self.inner.context_size()
    }

    fn prompt_tokens(&mut self, messages: &[Message]) -> Result<usize, GenerateError> {
        self.inner.prompt_tokens(messages)
    }

    fn count_tokens(&mut self, text: &str) -> Result<usize, GenerateError> {
        self.inner.count_tokens(text)
    }

    fn generate(
        &mut self,
        messages: &[Message],
        max_tokens: usize,
        cancel: &AtomicBool,
        on_text: &mut dyn FnMut(&str),
    ) -> Result<String, GenerateError> {
        self.last = messages.to_vec();
        self.inner.generate(messages, max_tokens, cancel, on_text)
    }
}

fn options() -> Options {
    let mut args = std::env::args().skip(1);
    let mut model = None;
    let mut context = None;
    let mut noisy = false;
    let mut json = false;
    let mut pad_minutes = 0;
    let mut terms = Vec::new();
    let mut meetings = Vec::new();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--model" => model = args.next().map(PathBuf::from),
            "--context" => context = args.next().and_then(|v| v.parse().ok()),
            "--noisy" => noisy = true,
            "--json" => json = true,
            "--terms" => {
                terms = args
                    .next()
                    .map(|v| v.split(',').map(|t| t.trim().to_owned()).collect())
                    .unwrap_or_default();
            }
            "--pad" => pad_minutes = args.next().and_then(|v| v.parse().ok()).unwrap_or(0),
            _ => meetings.push(PathBuf::from(arg)),
        }
    }
    Options {
        model: model.expect("--model is required"),
        context,
        noisy,
        pad_minutes,
        terms,
        json,
        meetings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use earshot_lib::store::Source;

    fn line(text: &str, origin: Option<usize>) -> Line {
        Line {
            source: Source::Them,
            start_ms: 0,
            text: text.into(),
            speaker: None,
            origin,
        }
    }

    fn question(json: &str) -> Question {
        serde_json::from_str(json).unwrap()
    }

    fn transcript(label: &str, segment_id: i64) -> Citation {
        Citation::Transcript {
            label: label.into(),
            segment_id,
            start_ms: 0,
        }
    }

    #[test]
    fn scores_facts_forbidden_text_and_citations() {
        let lines = [
            line("status chatter", None),
            line("it's a 502", Some(8)),
            line("the 502 again", Some(8)),
            line("unrelated", Some(3)),
        ];
        let question = question(
            r#"{"ask": "Which status?", "expect": ["502", "bad gateway"], "forbid": ["503"], "cite": [8], "cite_notes": ["gateway"]}"#,
        );
        let reply = Answer {
            markdown: "A 502, not a 503 [S2, S3, S1, S4, N1].".into(),
            sources: vec![
                transcript("S2", 1),
                transcript("S3", 2),
                transcript("S1", 0),
                transcript("S4", 3),
                Citation::Notes {
                    label: "N1".into(),
                    text: "- gateway errors".into(),
                },
            ],
        };

        let outcome = score(&question, &reply, &lines);

        assert_eq!((outcome.found, outcome.expected), (1, 2));
        assert_eq!(outcome.missing, ["bad gateway"]);
        assert_eq!(outcome.forbidden, ["503"]);
        assert_eq!((outcome.cited_right, outcome.cited), (3, 5));
        assert_eq!(
            outcome.cited_wrong,
            ["S1 (added): status chatter", "S4 (line 3): unrelated"]
        );
        assert!(!outcome.refused);
    }

    #[test]
    fn tells_a_right_refusal_from_a_wrong_one() {
        let refusal = Answer {
            markdown: "The meeting doesn't seem to cover that.".into(),
            sources: Vec::new(),
        };

        let unanswerable = score(
            &question(r#"{"ask": "Budget?", "answerable": false}"#),
            &refusal,
            &[],
        );
        let answerable = score(
            &question(r#"{"ask": "Ticket?", "expect": ["SUP-4821"]}"#),
            &refusal,
            &[],
        );

        assert!(unanswerable.correct_refusal() && !unanswerable.wrong_refusal());
        assert!(answerable.wrong_refusal() && !answerable.correct_refusal());
    }

    #[test]
    fn counts_a_refusal_with_a_curly_apostrophe() {
        let refusal = Answer {
            markdown: "The meeting doesn\u{2019}t seem to cover that.".into(),
            sources: Vec::new(),
        };

        let outcome = score(
            &question(r#"{"ask": "Budget?", "answerable": false}"#),
            &refusal,
            &[],
        );

        assert!(outcome.correct_refusal());
    }

    #[test]
    fn builds_the_history_as_questions_and_answers() {
        let messages = history(&[("Who?".into(), "Marcus.".into())]);

        let turns: Vec<(ChatRole, &str)> = messages
            .iter()
            .map(|m| (m.role, m.body_markdown.as_str()))
            .collect();
        assert_eq!(
            turns,
            [(ChatRole::User, "Who?"), (ChatRole::Assistant, "Marcus.")]
        );
    }

    #[test]
    fn every_meeting_fixture_has_questions_that_point_at_its_lines() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/meetings");
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let meeting: Meeting =
                serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
            let name = path.display();
            assert!(!meeting.questions.is_empty(), "{name} has no questions");
            assert!(
                meeting.questions.iter().any(|q| !q.answerable),
                "{name} has no question it can't answer"
            );
            let notes = passages(&meeting.notes);
            for q in &meeting.questions {
                assert_eq!(
                    q.answerable,
                    !q.expect.is_empty(),
                    "{name}: {} needs expect entries only when it can be answered",
                    q.ask
                );
                assert_eq!(
                    q.answerable,
                    !(q.cite.is_empty() && q.cite_notes.is_empty()),
                    "{name}: {} needs sources only when it can be answered",
                    q.ask
                );
                for &i in &q.cite {
                    assert!(i < meeting.segments.len(), "{name}: {} cites {i}", q.ask);
                }
                for n in &q.cite_notes {
                    assert!(
                        notes.iter().any(|p| contains_any(p, n)),
                        "{name}: {} cites notes {n}",
                        q.ask
                    );
                }
            }
        }
    }
}
