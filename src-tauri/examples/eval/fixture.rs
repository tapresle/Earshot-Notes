mod noise;
mod words;

use std::path::Path;
use std::time::Instant;

use earshot_lib::llm::llama::{LlamaGenerator, MAX_CONTEXT};
use earshot_lib::store::{Source, TranscriptSegment};
use noise::{noisier, padded};
use serde::Deserialize;
pub use words::contains_any;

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
            edited: false,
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

#[cfg(test)]
#[path = "fixture/tests.rs"]
mod tests;
