#[path = "summary_eval/checks.rs"]
mod checks;
#[path = "eval/fixture.rs"]
mod fixture;
#[path = "summary_eval/options.rs"]
mod options;
#[path = "summary_eval/recorder.rs"]
mod recorder;
#[path = "summary_eval/report.rs"]
mod report;

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use checks::{Group, Landing};
use earshot_lib::llm::generator::Generator;
use earshot_lib::llm::llama::LlamaGenerator;
use earshot_lib::store::DEFAULT_TITLE;
use earshot_lib::summarize::prompt::{self, DEFAULT_INSTRUCTIONS, transcript_line};
use earshot_lib::summarize::run::{Progress, Request, summarize};
use earshot_lib::summarize::title::suggest_title;
use fixture::Line;
use options::{Options, options};
use recorder::Recorder;
use report::print_markdown;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Meeting {
    title: Option<String>,
    notes: String,
    segments: Vec<fixture::Segment>,
    expect: Vec<String>,
    forbid: Vec<String>,
    #[serde(default)]
    together: Vec<Group>,
    #[serde(default)]
    title_words: Vec<String>,
}

#[derive(Serialize)]
struct Outcome {
    model: String,
    fixture: String,
    title: String,
    pad_minutes: u64,
    noisy: bool,
    load_seconds: f64,
    context_size: usize,
    prompt_tokens: usize,
    parts: usize,
    found_in_parts: Option<usize>,
    first_text_seconds: Option<f64>,
    total_seconds: f64,
    output_tokens: usize,
    writing_tokens_per_second: Option<f64>,
    found: usize,
    expected: usize,
    missing: Vec<String>,
    forbidden: Vec<String>,
    landed: Vec<Landing>,
    invented_tickets: Vec<String>,
    groups_apart: Vec<String>,
    generated_title: Option<String>,
    title_missing: Vec<String>,
    me_as_name: usize,
    doubled_you: usize,
    notes: String,
}

fn main() {
    let options = options();
    let (mut generator, load_seconds) = fixture::load(&options.model, options.context);
    generator.set_sampling(options.sampling);
    let model = fixture::file_name(&options.model);
    if !options.json {
        println!(
            "# {model}\n\nsampling: {}, context: {}\n",
            options.sampling_name,
            generator.context_size(),
        );
        if options.noisy || options.pad_minutes > 0 {
            println!(
                "transcripts: {}padded with {} minutes\n",
                if options.noisy { "noisy, " } else { "" },
                options.pad_minutes
            );
        }
    }
    let mut total_found = 0;
    let mut total_expected = 0;
    for path in &options.meetings {
        let mut outcome = evaluate(&mut generator, path, &options);
        outcome.model = model.clone();
        outcome.load_seconds = load_seconds;
        total_found += outcome.found;
        total_expected += outcome.expected;
        if options.json {
            println!("{}", serde_json::to_string(&outcome).expect("serializable"));
        } else {
            print_markdown(&outcome);
        }
    }
    if !options.json {
        println!("## Total\n\n{total_found} of {total_expected} specifics kept");
    }
}

struct Written {
    notes: String,
    condensed: String,
    parts: usize,
    first_text: Option<Duration>,
    total: Duration,
}

fn write_notes(generator: &mut LlamaGenerator, request: &Request) -> Written {
    let mut recorder = Recorder {
        inner: generator,
        outputs: Vec::new(),
    };
    let mut parts = 0;
    let mut first_text = None;
    let started = Instant::now();
    let notes = summarize(
        &mut recorder,
        request,
        &AtomicBool::new(false),
        &mut |progress| {
            if let Progress::Reading { parts: n, .. } = progress {
                parts = n;
            }
        },
        &mut |_| {
            first_text.get_or_insert_with(|| started.elapsed());
        },
    )
    .expect("summary failed");
    let total = started.elapsed();
    let condensed = recorder.outputs_before_the_last();
    if std::env::var_os("SHOW_PARTS").is_some() {
        eprintln!("{condensed}");
    }
    Written {
        notes,
        condensed,
        parts,
        first_text,
        total,
    }
}

fn count_prompt(generator: &mut LlamaGenerator, request: &Request) -> usize {
    let transcript = request
        .segments
        .iter()
        .map(transcript_line)
        .collect::<Vec<_>>()
        .join("\n");
    generator
        .prompt_tokens(&prompt::summary_messages(
            request.instructions,
            request.title,
            request.notes_markdown,
            request.terms,
            &transcript,
        ))
        .expect("couldn't count the prompt")
}

fn fixture_text(title: &str, notes: &str, lines: &[Line]) -> String {
    let spoken: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
    format!("{title}\n{notes}\n{}", spoken.join("\n"))
}

fn generate_title(generator: &mut LlamaGenerator, notes: &str) -> String {
    suggest_title(generator, notes, &AtomicBool::new(false))
        .expect("titling failed")
        .unwrap_or_default()
}

fn evaluate(generator: &mut LlamaGenerator, path: &Path, options: &Options) -> Outcome {
    let meeting: Meeting =
        serde_json::from_str(&std::fs::read_to_string(path).expect("unreadable fixture"))
            .expect("fixture isn't a meeting");
    let lines = fixture::prepared(&meeting.segments, options.pad_minutes, options.noisy);
    let title = meeting.title.as_deref().unwrap_or(DEFAULT_TITLE);
    let request = Request {
        title,
        notes_markdown: &meeting.notes,
        segments: &fixture::transcript(&lines),
        terms: &options.terms,
        instructions: DEFAULT_INSTRUCTIONS,
    };
    let prompt_tokens = count_prompt(generator, &request);
    let written = write_notes(generator, &request);
    let notes = written.notes;
    let output_tokens = generator
        .count_tokens(&notes)
        .expect("couldn't count the notes");
    let generated_title = meeting
        .title
        .is_none()
        .then(|| generate_title(generator, &notes));

    let expected = meeting.expect.len();
    let missing = checks::missing(&notes, &meeting.expect);
    let meeting_text = fixture_text(title, &meeting.notes, &lines);
    Outcome {
        model: String::new(),
        fixture: fixture::file_name(path),
        title: title.to_owned(),
        pad_minutes: options.pad_minutes,
        noisy: options.noisy,
        load_seconds: 0.0,
        context_size: generator.context_size(),
        prompt_tokens,
        parts: written.parts,
        found_in_parts: (written.parts > 0)
            .then(|| expected - checks::missing(&written.condensed, &meeting.expect).len()),
        first_text_seconds: written.first_text.map(|first| first.as_secs_f64()),
        total_seconds: written.total.as_secs_f64(),
        output_tokens,
        writing_tokens_per_second: written.first_text.map(|first| {
            output_tokens as f64 / (written.total - first).as_secs_f64().max(f64::EPSILON)
        }),
        found: expected - missing.len(),
        expected,
        missing,
        forbidden: checks::forbidden(&notes, &meeting.forbid, &meeting_text),
        landed: checks::landed(&notes, &meeting.expect),
        invented_tickets: checks::invented_tickets(&notes, &meeting_text),
        groups_apart: checks::groups_apart(&notes, &meeting.together),
        title_missing: generated_title.as_ref().map_or_else(Vec::new, |generated| {
            checks::missing(generated, &meeting.title_words)
        }),
        generated_title,
        me_as_name: checks::me_as_name(&notes),
        doubled_you: notes.to_lowercase().matches("you (you)").count(),
        notes,
    }
}
