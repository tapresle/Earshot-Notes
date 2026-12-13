use std::path::Path;
use std::time::Instant;

use earshot_lib::llm::llama::{LlamaGenerator, MAX_CONTEXT};
use earshot_lib::store::{Source, TranscriptSegment};

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub source: Source,
    pub start_ms: i64,
    pub text: String,
    pub origin: Option<usize>,
}

pub fn lines(segments: &[(Source, i64, String)]) -> Vec<Line> {
    segments
        .iter()
        .enumerate()
        .map(|(i, (source, start_ms, text))| Line {
            source: *source,
            start_ms: *start_ms,
            text: text.clone(),
            origin: Some(i),
        })
        .collect()
}

pub fn prepared(segments: &[(Source, i64, String)], pad_minutes: u64, noisy: bool) -> Vec<Line> {
    let mut out = lines(segments);
    if pad_minutes > 0 {
        out = padded(&out, pad_minutes);
    }
    if noisy {
        out = noisier(&out);
    }
    if std::env::var_os("SHOW_TRANSCRIPT").is_some() {
        for line in &out {
            eprintln!("[{}] {}: {}", line.start_ms, line.source.label(), line.text);
        }
    }
    out
}

pub fn transcript(lines: &[Line]) -> Vec<TranscriptSegment> {
    lines
        .iter()
        .enumerate()
        .map(|(i, line)| TranscriptSegment {
            id: i as i64,
            meeting_id: 1,
            source: line.source,
            start_ms: line.start_ms,
            end_ms: line.start_ms + 4000,
            text: line.text.clone(),
            language: Some("en".into()),
            speaker: None,
        })
        .collect()
}

pub fn load(model: &Path, context: Option<usize>) -> (LlamaGenerator, f64) {
    let loading = Instant::now();
    let limit = context.unwrap_or_else(|| {
        let file_name = model.file_name().unwrap().to_string_lossy();
        earshot_lib::models::KNOWN_MODELS
            .iter()
            .find(|k| k.file_name == file_name)
            .map_or(MAX_CONTEXT, |k| k.context_limit)
    });
    let generator =
        LlamaGenerator::load_with_context_limit(model, limit).expect("couldn't load the model");
    (generator, loading.elapsed().as_secs_f64())
}

pub fn file_name(path: &Path) -> String {
    path.file_name().unwrap().to_string_lossy().into_owned()
}

pub fn contains_any(text: &str, alternatives: &str) -> bool {
    let lower = text.to_lowercase();
    alternatives
        .split('|')
        .any(|a| lower.contains(&a.to_lowercase()))
}

const PROJECTS: &[&str] = &[
    "the onboarding redesign",
    "the mobile release",
    "the reporting dashboards",
    "the search rewrite",
    "the data retention work",
    "the accessibility audit",
    "the partner portal",
    "the pricing page",
];
const PEOPLE: &[&str] = &["Ana", "Theo", "Rosa", "Kenji", "Lena", "Omar"];
const DONE: &[&str] = &[
    "finished the first round of reviews",
    "merged the last of the cleanup changes",
    "got through most of the open bugs",
    "wrapped up the design pass",
    "ran the load test again",
];
const NEXT: &[&str] = &[
    "the next step is more testing",
    "we're waiting on feedback from the design team",
    "it should be ready for review next week",
    "there's nothing blocking it right now",
    "we still need to write the docs",
];

fn padded(meeting: &[Line], minutes: u64) -> Vec<Line> {
    let mut rng = Lcg(8);
    let lines = minutes * 10;
    let block = lines / 4;
    let mut out = Vec::new();
    let mut clock = 0;
    let status = |rng: &mut Lcg, out: &mut Vec<Line>, clock: &mut i64| {
        for _ in 0..block {
            let pick =
                |rng: &mut Lcg, list: &[&'static str]| list[rng.below(list.len() as u64) as usize];
            let (source, text) = match rng.below(3) {
                0 => (
                    Source::Me,
                    format!(
                        "okay, {}, how's {} going",
                        pick(rng, PEOPLE),
                        pick(rng, PROJECTS)
                    ),
                ),
                1 => (
                    Source::Them,
                    format!(
                        "for {}, we {} and {}",
                        pick(rng, PROJECTS),
                        pick(rng, DONE),
                        pick(rng, NEXT)
                    ),
                ),
                _ => (
                    Source::Them,
                    format!(
                        "{} here, nothing new from me on {}",
                        pick(rng, PEOPLE),
                        pick(rng, PROJECTS)
                    ),
                ),
            };
            out.push(Line {
                source,
                start_ms: *clock,
                text,
                origin: None,
            });
            *clock += 6000;
        }
    };
    let quarter = meeting.len().div_ceil(4);
    for chunk in meeting.chunks(quarter.max(1)) {
        status(&mut rng, &mut out, &mut clock);
        let base = chunk[0].start_ms;
        for line in chunk {
            out.push(Line {
                start_ms: clock + line.start_ms - base,
                ..line.clone()
            });
        }
        clock += chunk.last().map_or(0, |c| c.start_ms - base) + 6000;
    }
    out
}

struct Lcg(u64);

impl Lcg {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

const FILLERS: &[&str] = &["um", "uh", "so", "like", "you know", "I mean", "yeah"];

const ASIDES: &[(Source, &str)] = &[
    (
        Source::Them,
        "sorry, can you hear me okay? my audio's been weird today",
    ),
    (Source::Me, "yeah, you're a little quiet but it's fine"),
    (
        Source::Them,
        "hang on, let me share my screen. can everyone see that",
    ),
    (Source::Me, "not yet. okay, now it's there"),
    (Source::Them, "sorry, I was on mute"),
    (Source::Me, "no worries. did everyone have a good weekend"),
    (Source::Them, "it was fine. raining the whole time though"),
    (Source::Me, "let me just pull up the ticket, one second"),
    (Source::Them, "I think someone else just joined, hi"),
    (Source::Me, "okay, I think we're good, where were we"),
];

fn noisier(clean: &[Line]) -> Vec<Line> {
    let mut rng = Lcg(70);
    let mut out = Vec::new();
    for (index, line) in clean.iter().enumerate() {
        if rng.below(4) == 0 {
            let (source, aside) = ASIDES[index % ASIDES.len()];
            out.push(Line {
                source,
                start_ms: line.start_ms - 1500,
                text: aside.to_owned(),
                origin: None,
            });
        }
        let mut words: Vec<String> = line.text.split_whitespace().map(str::to_owned).collect();
        if rng.below(3) == 0 {
            let filler = FILLERS[rng.below(FILLERS.len() as u64) as usize];
            words.insert(0, format!("{filler},"));
        }
        if let Some(first) = words.first_mut() {
            *first = first.to_lowercase();
        }
        for word in &mut words {
            if rng.below(6) == 0 {
                *word = word.trim_end_matches([',', '.']).to_owned();
            }
        }
        let pieces: Vec<Vec<String>> = if words.len() > 12 && rng.below(2) == 0 {
            let at = words.len() / 2;
            vec![words[..at].to_vec(), words[at..].to_vec()]
        } else {
            vec![words]
        };
        let mut offset = 0;
        for piece in pieces {
            out.push(Line {
                source: line.source,
                start_ms: line.start_ms + offset,
                text: piece.join(" "),
                origin: line.origin,
            });
            if line.source == Source::Them && rng.below(3) == 0 {
                out.push(Line {
                    source: Source::Me,
                    start_ms: line.start_ms + offset + 400,
                    text: piece[..piece.len().min(6)].join(" "),
                    origin: line.origin,
                });
            }
            offset += 2000;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meeting() -> Vec<(Source, i64, String)> {
        (0..40)
            .map(|i| {
                (
                    if i % 2 == 0 { Source::Me } else { Source::Them },
                    i * 5000,
                    format!("Line number {i} says something long enough to split in two pieces."),
                )
            })
            .collect()
    }

    #[test]
    fn padding_and_noise_keep_each_fixture_line_s_origin() {
        let lines = prepared(&meeting(), 20, true);

        for line in &lines {
            if let Some(origin) = line.origin {
                let number = format!("number {origin} ");
                assert!(
                    line.text.contains(&number) || !line.text.contains("number"),
                    "{line:?}"
                );
            }
        }
        let origins: std::collections::BTreeSet<usize> =
            lines.iter().filter_map(|l| l.origin).collect();
        assert_eq!(origins.len(), 40);
        assert!(lines.iter().any(|l| l.origin.is_none()));
    }

    #[test]
    fn padding_adds_status_lines_with_no_origin() {
        let lines = prepared(&meeting(), 20, false);

        assert_eq!(lines.len(), 40 + 4 * 50);
        assert_eq!(lines.iter().filter(|l| l.origin.is_some()).count(), 40);
    }
}
