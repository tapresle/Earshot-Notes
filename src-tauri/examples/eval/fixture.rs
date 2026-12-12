use std::path::Path;
use std::time::Instant;

use earshot_lib::llm::llama::{LlamaGenerator, MAX_CONTEXT};
use earshot_lib::store::{Source, TranscriptSegment};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(untagged)]
pub enum Segment {
    Named(Source, i64, String, String),
    Plain(Source, i64, String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub source: Source,
    pub start_ms: i64,
    pub text: String,
    pub speaker: Option<String>,
    pub origin: Option<usize>,
}

impl Line {
    fn label(&self) -> &str {
        self.speaker.as_deref().unwrap_or(self.source.label())
    }
}

pub fn lines(segments: &[Segment]) -> Vec<Line> {
    segments
        .iter()
        .enumerate()
        .map(|(i, segment)| {
            let (source, start_ms, text, speaker) = match segment {
                Segment::Named(source, start_ms, text, speaker) => {
                    (source, start_ms, text, Some(speaker.clone()))
                }
                Segment::Plain(source, start_ms, text) => (source, start_ms, text, None),
            };
            Line {
                source: *source,
                start_ms: *start_ms,
                text: text.clone(),
                speaker,
                origin: Some(i),
            }
        })
        .collect()
}

pub fn prepared(segments: &[Segment], pad_minutes: u64, noisy: bool) -> Vec<Line> {
    let mut out = lines(segments);
    if pad_minutes > 0 {
        out = padded(&out, pad_minutes);
    }
    if noisy {
        out = noisier(&out);
    }
    if std::env::var_os("SHOW_TRANSCRIPT").is_some() {
        for line in &out {
            eprintln!("[{}] {}: {}", line.start_ms, line.label(), line.text);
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
            speaker: line.speaker.clone(),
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
        .any(|a| contains_word(&lower, &a.to_lowercase()))
}

fn contains_word(text: &str, word: &str) -> bool {
    let (Some(first), Some(last)) = (word.chars().next(), word.chars().last()) else {
        return false;
    };
    text.match_indices(word).any(|(at, _)| {
        let rest = &text[at + word.len()..];
        let suffixes: &[&str] = if last.is_ascii_digit() {
            &["st", "nd", "rd", "th"]
        } else if last.is_alphabetic() {
            &["s", "es"]
        } else {
            &[]
        };
        starts(&text[..at], first)
            && (ends(rest, last)
                || suffixes.iter().any(|suffix| {
                    rest.strip_prefix(suffix)
                        .is_some_and(|r| ends(r, suffix.chars().last().unwrap()))
                }))
    })
}

fn starts(before: &str, first: char) -> bool {
    let mut chars = before.chars().rev();
    edge(first, chars.next(), chars.next())
}

fn ends(after: &str, last: char) -> bool {
    let mut chars = after.chars();
    edge(last, chars.next(), chars.next())
}

fn edge(own: char, next: Option<char>, beyond: Option<char>) -> bool {
    if !own.is_alphanumeric() {
        return true;
    }
    match next {
        None => true,
        Some(c) if c.is_alphanumeric() => false,
        Some(',' | '.') if own.is_ascii_digit() => !beyond.is_some_and(|c| c.is_ascii_digit()),
        Some(_) => true,
    }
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
                speaker: None,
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
                speaker: None,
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
                speaker: line.speaker.clone(),
                origin: line.origin,
            });
            if line.source == Source::Them && rng.below(3) == 0 {
                out.push(Line {
                    source: Source::Me,
                    start_ms: line.start_ms + offset + 400,
                    text: piece[..piece.len().min(6)].join(" "),
                    speaker: None,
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

    fn meeting() -> Vec<Segment> {
        (0..40)
            .map(|i| {
                Segment::Plain(
                    if i % 2 == 0 { Source::Me } else { Source::Them },
                    i * 5000,
                    format!("Line number {i} says something long enough to split in two pieces."),
                )
            })
            .collect()
    }

    #[test]
    fn named_lines_keep_their_speaker_through_noise() {
        let named_lines: Vec<String> = (0..12)
            .map(|i| {
                format!(
                    r#"["them", {}, "Search is complaint number {i} from customers this quarter.", "Marisol Ortega"]"#,
                    i * 5000
                )
            })
            .collect();
        let json = format!(r#"[{}, ["me", 60000, "Agreed."]]"#, named_lines.join(", "));
        let segments: Vec<Segment> = serde_json::from_str(&json).unwrap();

        let lines = prepared(&segments, 0, true);
        let transcript = transcript(&lines);

        let named: Vec<&str> = transcript
            .iter()
            .filter(|s| s.source == Source::Them && lines[s.id as usize].origin.is_some())
            .map(|s| s.speaker_label())
            .collect();
        assert!(named.len() >= 12, "{named:?}");
        assert!(
            named.iter().all(|label| *label == "Marisol Ortega"),
            "{named:?}"
        );
        let me: Vec<&TranscriptSegment> = transcript
            .iter()
            .filter(|s| s.source == Source::Me)
            .collect();
        assert!(me.len() > 1, "the noise adds at least one echo");
        assert!(me.iter().all(|s| s.speaker.is_none()), "{me:?}");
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
    fn matches_whole_words_in_any_case() {
        assert!(contains_any("Customers on Lakeside", "lakeside"));
        assert!(contains_any("Is it a 502?", "503|502"));
        assert!(!contains_any("It's included.", "clud"));
        assert!(!contains_any("The 2021 plan", "21|twenty-first"));
        assert!(!contains_any("Version 14.2 shipped", "4.2"));
    }

    #[test]
    fn keeps_digits_joined_by_commas_and_points_together() {
        assert!(!contains_any("It costs 4,500 a year", "500"));
        assert!(!contains_any("Took 1.502 seconds", "502"));
        assert!(contains_any("Seats: 500, then more", "500"));
        assert!(contains_any("It ends at 500.", "500"));
    }

    #[test]
    fn matches_entries_with_punctuation_and_digits() {
        assert!(contains_any("Fixes SUP-4821.", "SUP-4821"));
        assert!(contains_any("under 0.5% errors", "half a percent|0.5%"));
        assert!(contains_any("about $48,000 a year", "48,000|48000"));
        assert!(contains_any("error: invalid_grant.", "invalid_grant"));
        assert!(contains_any("roll back 4.2, then", "4.2"));
    }

    #[test]
    fn matches_plurals_of_words() {
        assert!(contains_any("Use the hotspots", "hotspot"));
        assert!(contains_any("Bigger batches", "batch"));
        assert!(contains_any("Issue the refunds", "refund"));
        assert!(!contains_any("A hotspotter", "hotspot"));
        assert!(!contains_any("SUP-48210", "SUP-4821"));
    }

    #[test]
    fn matches_ordinals_of_numbers() {
        assert!(contains_any("Keys on November 21st.", "21|twenty-first"));
        assert!(contains_any("the 22nd and 23rd", "23"));
        assert!(contains_any("not the 14th", "14th|fourteenth"));
        assert!(!contains_any("the 21sts", "21"));
    }

    #[test]
    fn padding_adds_status_lines_with_no_origin() {
        let lines = prepared(&meeting(), 20, false);

        assert_eq!(lines.len(), 40 + 4 * 50);
        assert_eq!(lines.iter().filter(|l| l.origin.is_some()).count(), 40);
    }
}
