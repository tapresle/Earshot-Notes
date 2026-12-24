#[path = "eval/fixture.rs"]
mod fixture;

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use earshot_lib::llm::generator::{GenerateError, Generator};
use earshot_lib::llm::llama::{LlamaGenerator, Sampling};
use earshot_lib::llm::template::Message;
use earshot_lib::marks::Mark;
use earshot_lib::store::{DEFAULT_TITLE, TranscriptSegment};
use earshot_lib::summarize::label::LABEL;
use earshot_lib::summarize::prompt::{self, DEFAULT_INSTRUCTIONS, transcript_line};
use earshot_lib::summarize::run::{Progress, Request, summarize};
use earshot_lib::summarize::title::suggest_title;
use fixture::contains_any;
use serde::{Deserialize, Serialize};

const PROMPT_EXAMPLES: &[&str] = &[
    "Dana",
    "Lindgren",
    "Lindgrin",
    "export job",
    "empty folders",
    "lunar rover",
    "Moon",
    "dragon",
];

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
    #[serde(default)]
    marks: Vec<MarkedMoment>,
}

#[derive(Deserialize)]
struct MarkedMoment {
    line: usize,
    expect: Vec<String>,
}

#[derive(Deserialize)]
struct Group {
    heading: Option<String>,
    expect: Vec<String>,
}

#[derive(Serialize)]
struct Landing {
    specific: String,
    headings: Vec<String>,
}

struct Options {
    model: PathBuf,
    sampling: Sampling,
    sampling_name: String,
    context: Option<usize>,
    noisy: bool,
    pad_minutes: u64,
    terms: Vec<String>,
    mark_seconds: Option<i64>,
    json: bool,
    meetings: Vec<PathBuf>,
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
    mark_seconds: Option<i64>,
    marked_found: usize,
    marked_expected: usize,
    marked_missing: Vec<String>,
    labels_written: usize,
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

fn print_markdown(outcome: &Outcome) {
    println!(
        "## {} ({})\n\n{:.1} s, {}, {} of {} specifics kept",
        outcome.title,
        outcome.fixture,
        outcome.total_seconds,
        if outcome.parts > 0 {
            format!("condensed in {} parts", outcome.parts)
        } else {
            "one pass".into()
        },
        outcome.found,
        outcome.expected,
    );
    if outcome.marked_expected > 0 {
        println!(
            "{} of {} details of the marked moments kept ({})",
            outcome.marked_found,
            outcome.marked_expected,
            match outcome.mark_seconds {
                Some(seconds) => format!("marked, {seconds} s before each click"),
                None => "not marked".into(),
            }
        );
    }
    if outcome.labels_written > 0 {
        println!(
            "the model wrote the label {} times, before the app removed it",
            outcome.labels_written
        );
    }
    if !outcome.marked_missing.is_empty() {
        println!(
            "missing from the marked moments: {}",
            outcome.marked_missing.join(", ")
        );
    }
    if !outcome.missing.is_empty() {
        println!("missing: {}", outcome.missing.join(", "));
    }
    if outcome.me_as_name > 0 || outcome.doubled_you > 0 {
        println!(
            "\"Me\" as a name: {}, \"You (you)\": {}",
            outcome.me_as_name, outcome.doubled_you
        );
    }
    if !outcome.forbidden.is_empty() {
        println!("forbidden text present: {}", outcome.forbidden.join(", "));
    }
    if !outcome.invented_tickets.is_empty() {
        println!("invented tickets: {}", outcome.invented_tickets.join(", "));
    }
    if !outcome.groups_apart.is_empty() {
        println!("not under one heading: {}", outcome.groups_apart.join("; "));
    }
    if let Some(title) = &outcome.generated_title {
        print!("generated title: {title}");
        if outcome.title_missing.is_empty() {
            println!();
        } else {
            println!(" (lacks {})", outcome.title_missing.join(", "));
        }
    }
    println!("\nWhere each specific landed:\n");
    for landing in &outcome.landed {
        let headings = if landing.headings.is_empty() {
            "missing".to_owned()
        } else {
            landing
                .headings
                .iter()
                .map(|h| {
                    if h.is_empty() {
                        "(before any heading)"
                    } else {
                        h
                    }
                })
                .collect::<Vec<_>>()
                .join("; ")
        };
        println!("- {}: {headings}", landing.specific);
    }
    println!("\n```markdown\n{}\n```\n", outcome.notes.trim());
}

fn evaluate(generator: &mut LlamaGenerator, path: &Path, options: &Options) -> Outcome {
    let Options {
        noisy: noisy_transcript,
        pad_minutes,
        ref terms,
        mark_seconds,
        ..
    } = *options;
    let meeting: Meeting =
        serde_json::from_str(&std::fs::read_to_string(path).expect("unreadable fixture"))
            .expect("fixture isn't a meeting");
    let lines = fixture::prepared(&meeting.segments, pad_minutes, noisy_transcript);
    let segments = fixture::transcript(&lines);
    let marks = mark_seconds
        .map(|seconds| clicks(&meeting.marks, &lines, &segments, seconds))
        .unwrap_or_default();
    let transcript = segments
        .iter()
        .map(transcript_line)
        .collect::<Vec<_>>()
        .join("\n");
    let title = meeting.title.as_deref().unwrap_or(DEFAULT_TITLE);
    let prompt_tokens = generator
        .prompt_tokens(&prompt::summary_messages(
            DEFAULT_INSTRUCTIONS,
            title,
            &meeting.notes,
            terms,
            &transcript,
        ))
        .expect("couldn't count the prompt");
    let cancel = AtomicBool::new(false);
    let started = Instant::now();
    let mut parts = 0;
    let mut first_text = None;
    let request = Request {
        title,
        notes_markdown: &meeting.notes,
        segments: &segments,
        marks: &marks,
        terms,
        instructions: DEFAULT_INSTRUCTIONS,
    };
    let mut recorder = Recorder {
        inner: generator,
        outputs: Vec::new(),
    };
    let notes = summarize(
        &mut recorder,
        &request,
        &cancel,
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
    let condensed = recorder.outputs[..recorder.outputs.len() - 1].join("\n");
    if std::env::var_os("SHOW_PARTS").is_some() {
        eprintln!("{condensed}");
    }
    let labels_written = labels_in(&recorder.outputs);
    let elapsed = started.elapsed();
    let output_tokens = generator
        .count_tokens(&notes)
        .expect("couldn't count the notes");
    let writing_tokens_per_second = first_text
        .map(|first| output_tokens as f64 / (elapsed - first).as_secs_f64().max(f64::EPSILON));

    let has = |alternatives: &str| contains_any(&notes, alternatives);
    let missing: Vec<String> = meeting.expect.iter().filter(|e| !has(e)).cloned().collect();
    let found_in_parts = (parts > 0).then(|| {
        meeting
            .expect
            .iter()
            .filter(|e| contains_any(&condensed, e))
            .count()
    });
    let label_left = notes.contains("IMPORTANT").then(|| "IMPORTANT".to_owned());
    let mut forbidden: Vec<String> = meeting.forbid.iter().filter(|f| has(f)).cloned().collect();
    let fixture_text = format!(
        "{title}\n{}\n{}",
        meeting.notes,
        lines
            .iter()
            .map(|line| line.text.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    );
    forbidden.extend(
        PROMPT_EXAMPLES
            .iter()
            .filter(|e| !contains_any(&fixture_text, e) && has(e))
            .map(|e| format!("{e} (a prompt example)")),
    );
    forbidden.extend(label_left);
    let invented_tickets = tickets(&notes)
        .into_iter()
        .filter(|t| !tickets(&fixture_text).contains(t))
        .collect();
    let landed = meeting
        .expect
        .iter()
        .map(|specific| Landing {
            specific: specific.clone(),
            headings: landings(&notes, specific),
        })
        .collect();
    let marked: Vec<&String> = meeting.marks.iter().flat_map(|m| &m.expect).collect();
    let marked_missing: Vec<String> = marked
        .iter()
        .filter(|e| !has(e))
        .map(|e| (*e).clone())
        .collect();
    let sections = sections(&notes);
    let groups_apart = meeting
        .together
        .iter()
        .filter(|group| !sections.iter().any(|section| section.holds(group)))
        .map(|group| {
            format!(
                "{} under {}",
                group.expect.join(", "),
                group.heading.as_deref().unwrap_or("one heading")
            )
        })
        .collect();
    let generated_title = meeting.title.is_none().then(|| {
        suggest_title(generator, &notes, &cancel)
            .expect("titling failed")
            .unwrap_or_default()
    });
    let title_missing = generated_title.as_ref().map_or_else(Vec::new, |generated| {
        meeting
            .title_words
            .iter()
            .filter(|w| !contains_any(generated, w))
            .cloned()
            .collect()
    });
    Outcome {
        model: String::new(),
        fixture: fixture::file_name(path),
        title: title.to_owned(),
        pad_minutes,
        noisy: noisy_transcript,
        load_seconds: 0.0,
        context_size: generator.context_size(),
        prompt_tokens,
        parts,
        found_in_parts,
        first_text_seconds: first_text.map(|d| d.as_secs_f64()),
        total_seconds: elapsed.as_secs_f64(),
        output_tokens,
        writing_tokens_per_second,
        found: meeting.expect.len() - missing.len(),
        expected: meeting.expect.len(),
        missing,
        mark_seconds,
        marked_found: marked.len() - marked_missing.len(),
        marked_expected: marked.len(),
        marked_missing,
        labels_written,
        forbidden,
        landed,
        invented_tickets,
        groups_apart,
        generated_title,
        title_missing,
        me_as_name: me_as_name(&notes),
        doubled_you: notes.to_lowercase().matches("you (you)").count(),
        notes,
    }
}

fn clicks(
    moments: &[MarkedMoment],
    lines: &[fixture::Line],
    segments: &[TranscriptSegment],
    seconds: i64,
) -> Vec<Mark> {
    moments
        .iter()
        .enumerate()
        .map(|(id, moment)| {
            let spoken = lines
                .iter()
                .rposition(|line| line.origin == Some(moment.line))
                .expect("a mark names a line that isn't in the fixture");
            let to_ms = segments[spoken].end_ms;
            Mark {
                id: id as i64,
                from_ms: (to_ms - seconds * 1000).max(0),
                to_ms,
            }
        })
        .collect()
}

fn tickets(text: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for word in text.split(|c: char| !c.is_ascii_alphanumeric() && c != '-') {
        let Some((key, number)) = word.split_once('-') else {
            continue;
        };
        let is_ticket = key.len() >= 2
            && key.starts_with(|c: char| c.is_ascii_uppercase())
            && key
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
            && !number.is_empty()
            && number.chars().all(|c| c.is_ascii_digit());
        if is_ticket && !found.iter().any(|t| t == word) {
            found.push(word.to_owned());
        }
    }
    found
}

fn heading(line: &str) -> Option<(usize, &str)> {
    let line = line.trim_start();
    let level = line.chars().take_while(|c| *c == '#').count();
    let text = line[level..].strip_prefix(' ')?;
    (level > 0).then(|| (level, text.trim()))
}

fn landings(notes: &str, specific: &str) -> Vec<String> {
    let mut current = "";
    let mut found: Vec<String> = Vec::new();
    for line in notes.lines() {
        if let Some((_, text)) = heading(line) {
            current = text;
        }
        if contains_any(line, specific) && !found.iter().any(|h| h == current) {
            found.push(current.to_owned());
        }
    }
    found
}

struct Section {
    heading: String,
    text: String,
}

impl Section {
    fn holds(&self, group: &Group) -> bool {
        group
            .heading
            .as_deref()
            .is_none_or(|h| contains_any(&self.heading, h))
            && group.expect.iter().all(|e| contains_any(&self.text, e))
    }
}

fn sections(notes: &str) -> Vec<Section> {
    let lines: Vec<&str> = notes.lines().collect();
    lines
        .iter()
        .enumerate()
        .filter_map(|(start, line)| {
            let (level, text) = heading(line)?;
            let end = lines[start + 1..]
                .iter()
                .position(|l| heading(l).is_some_and(|(other, _)| other <= level))
                .map_or(lines.len(), |offset| start + 1 + offset);
            Some(Section {
                heading: text.to_owned(),
                text: lines[start..end].join("\n"),
            })
        })
        .collect()
}

struct Recorder<'a> {
    inner: &'a mut LlamaGenerator,
    outputs: Vec<String>,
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
        let reply = self.inner.generate(messages, max_tokens, cancel, on_text)?;
        self.outputs.push(reply.clone());
        Ok(reply)
    }
}

fn labels_in(outputs: &[String]) -> usize {
    outputs
        .iter()
        .map(|output| output.to_uppercase().matches(LABEL).count())
        .sum()
}

fn me_as_name(notes: &str) -> usize {
    notes
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| *word == "Me")
        .count()
}

fn options() -> Options {
    let mut args = std::env::args().skip(1);
    let mut model = None;
    let mut sampling = (Sampling::FAITHFUL, "faithful".to_owned());
    let mut context = None;
    let mut noisy = false;
    let mut json = false;
    let mut pad_minutes = 0;
    let mut terms = Vec::new();
    let mut mark_seconds = None;
    let mut meetings = Vec::new();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--model" => model = args.next().map(PathBuf::from),
            "--sampling" => {
                let name = args.next().expect("--sampling needs a value");
                let chosen = match name.as_str() {
                    "faithful" => Sampling::FAITHFUL,
                    "gemma4" => Sampling::GEMMA_4,
                    other => panic!("unknown sampling {other}"),
                };
                sampling = (chosen, name);
            }
            "--context" => {
                context = args.next().and_then(|v| v.parse().ok());
            }
            "--noisy" => noisy = true,
            "--json" => json = true,
            "--terms" => {
                terms = args
                    .next()
                    .map(|v| v.split(',').map(|t| t.trim().to_owned()).collect())
                    .unwrap_or_default();
            }
            "--marks" => {
                let seconds = args.next().and_then(|v| v.parse().ok());
                mark_seconds = Some(seconds.expect("--marks needs a number of seconds"));
            }
            "--pad" => {
                pad_minutes = args.next().and_then(|v| v.parse().ok()).unwrap_or(0);
            }
            _ => meetings.push(PathBuf::from(arg)),
        }
    }
    Options {
        model: model.expect("--model is required"),
        sampling: sampling.0,
        sampling_name: sampling.1,
        context,
        noisy,
        pad_minutes,
        terms,
        mark_seconds,
        json,
        meetings,
    }
}

#[cfg(test)]
#[path = "summary_eval/tests.rs"]
mod tests;
