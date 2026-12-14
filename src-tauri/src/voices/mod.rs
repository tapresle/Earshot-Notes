pub mod cluster;
pub mod embed;
pub mod job;
pub mod labels;
pub mod live;

use std::path::PathBuf;

use embed::PartReader;
pub use embed::VoiceModel;

pub const DEFAULT_THRESHOLD: f32 = 0.45;

#[derive(Debug, thiserror::Error)]
pub enum VoiceError {
    #[error("the voice model couldn't be loaded: {0}")]
    Model(String),
    #[error("the voice engine failed: {0}")]
    Engine(&'static str),
    #[error("{} is not 16 kHz mono 16-bit audio", .0.display())]
    Format(PathBuf),
    #[error("couldn't read {}: {reason}", path.display())]
    Audio { path: PathBuf, reason: String },
}

#[derive(Debug, Clone)]
pub struct Part {
    pub offset_ms: i64,
    pub path: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Line {
    pub start_ms: i64,
    pub end_ms: i64,
}

pub fn group_lines(
    model: &VoiceModel,
    parts: &[Part],
    lines: &[Line],
    threshold: f32,
) -> Result<Vec<Option<usize>>, VoiceError> {
    let mut readers = open_in_order(parts)?;
    let mut embedded = Vec::new();
    let mut embeddings = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let Some((offset_ms, reader)) = part_for(&mut readers, line) else {
            continue;
        };
        let samples = reader.read(line.start_ms - offset_ms, line.end_ms - offset_ms)?;
        if let Some(embedding) = model.embed(&samples)? {
            embedded.push(index);
            embeddings.push(embedding);
        }
    }
    let groups = cluster::average_linkage(&embeddings, threshold);
    let mut result = vec![None; lines.len()];
    for (index, group) in embedded.into_iter().zip(groups) {
        result[index] = Some(group);
    }
    Ok(result)
}

fn open_in_order(parts: &[Part]) -> Result<Vec<(i64, PartReader)>, VoiceError> {
    let mut readers = parts
        .iter()
        .map(|part| Ok((part.offset_ms, PartReader::open(&part.path)?)))
        .collect::<Result<Vec<_>, VoiceError>>()?;
    readers.sort_by_key(|(offset_ms, _)| *offset_ms);
    Ok(readers)
}

fn part_for<'a>(
    readers: &'a mut [(i64, PartReader)],
    line: &Line,
) -> Option<(i64, &'a mut PartReader)> {
    let spans: Vec<(i64, i64)> = readers
        .iter()
        .map(|(offset_ms, reader)| (*offset_ms, reader.duration_ms()))
        .collect();
    let index = covering_part(&spans, line)?;
    let (offset_ms, reader) = &mut readers[index];
    Some((*offset_ms, reader))
}

fn covering_part(spans: &[(i64, i64)], line: &Line) -> Option<usize> {
    spans.iter().rposition(|(offset_ms, duration_ms)| {
        *offset_ms <= line.start_ms && line.start_ms < offset_ms + duration_ms
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(start_ms: i64, end_ms: i64) -> Line {
        Line { start_ms, end_ms }
    }

    #[test]
    fn finds_the_part_that_holds_the_start_of_a_line() {
        let spans = [(0, 60_000), (90_000, 30_000)];
        assert_eq!(covering_part(&spans, &line(1_000, 4_000)), Some(0));
        assert_eq!(covering_part(&spans, &line(95_000, 99_000)), Some(1));
    }

    #[test]
    fn finds_no_part_for_a_line_between_parts() {
        let spans = [(0, 60_000), (90_000, 30_000)];
        assert_eq!(covering_part(&spans, &line(70_000, 75_000)), None);
        assert_eq!(covering_part(&spans, &line(120_000, 121_000)), None);
    }

    #[test]
    fn the_fetched_library_matches_the_crate_version() {
        let fetched = include_str!("../../../scripts/fetch-native.sh")
            .lines()
            .find_map(|line| line.strip_prefix("SHERPA_VERSION=\""))
            .and_then(|rest| rest.strip_suffix('"'));
        let locked = include_str!("../../Cargo.lock")
            .split("[[package]]")
            .find(|package| package.contains("name = \"sherpa-onnx\"\n"))
            .and_then(|package| {
                package
                    .lines()
                    .find_map(|line| line.strip_prefix("version = \""))
            })
            .and_then(|rest| rest.strip_suffix('"'));
        assert!(fetched.is_some(), "no SHERPA_VERSION line");
        assert_eq!(fetched, locked);
    }

    #[test]
    fn prefers_the_later_part_where_two_overlap() {
        let spans = [(0, 60_000), (50_000, 30_000)];
        assert_eq!(covering_part(&spans, &line(55_000, 58_000)), Some(1));
    }
}
