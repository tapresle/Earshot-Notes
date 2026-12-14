use std::collections::HashMap;
use std::path::{Path, PathBuf};

use earshot_lib::voices::{DEFAULT_THRESHOLD, Line, Part, VoiceModel, group_lines};
use serde::Deserialize;

const MODEL: &str = "tests/models/campplus-en-voxceleb-16k.onnx";
const MEETING: &str = "tests/fixtures/speakers-4-voices.wav";
const TURNS: &str = "tests/fixtures/speakers-4-voices.json";
const MIN_CORRECT_TURNS: usize = 30;

#[derive(Deserialize)]
struct Turn {
    speaker: String,
    start_ms: i64,
    end_ms: i64,
}

fn turns() -> Vec<Turn> {
    serde_json::from_str(&std::fs::read_to_string(TURNS).unwrap()).unwrap()
}

fn lines(turns: &[Turn]) -> Vec<Line> {
    turns
        .iter()
        .map(|turn| Line {
            start_ms: turn.start_ms,
            end_ms: turn.end_ms,
        })
        .collect()
}

fn model() -> VoiceModel {
    VoiceModel::load(Path::new(MODEL)).unwrap()
}

fn correct_turns(turns: &[Turn], groups: &[Option<usize>]) -> usize {
    let mut votes: HashMap<&str, HashMap<usize, usize>> = HashMap::new();
    for (turn, group) in turns.iter().zip(groups) {
        if let Some(group) = group {
            *votes
                .entry(&turn.speaker)
                .or_default()
                .entry(*group)
                .or_default() += 1;
        }
    }
    let mut pairs: Vec<(usize, &str, usize)> = votes
        .iter()
        .flat_map(|(speaker, counts)| {
            counts
                .iter()
                .map(move |(group, count)| (*count, *speaker, *group))
        })
        .collect();
    pairs.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(b.1)).then(a.2.cmp(&b.2)));
    let (mut speakers, mut groups_taken) = (Vec::new(), Vec::new());
    let mut correct = 0;
    for (count, speaker, group) in pairs {
        if !speakers.contains(&speaker) && !groups_taken.contains(&group) {
            speakers.push(speaker);
            groups_taken.push(group);
            correct += count;
        }
    }
    correct
}

#[test]
fn groups_a_synthetic_meeting_of_four_voices() {
    let turns = turns();
    let parts = [Part {
        offset_ms: 0,
        path: PathBuf::from(MEETING),
    }];
    let groups = group_lines(&model(), &parts, &lines(&turns), DEFAULT_THRESHOLD).unwrap();
    let correct = correct_turns(&turns, &groups);
    assert!(
        correct >= MIN_CORRECT_TURNS,
        "{correct} of {} turns correct: {groups:?}",
        turns.len()
    );
}

#[test]
fn reads_a_meeting_split_into_parts_at_their_offsets() {
    let turns = turns();
    let whole = [Part {
        offset_ms: 0,
        path: PathBuf::from(MEETING),
    }];
    let dir = tempfile::tempdir().unwrap();
    let split_ms = turns[20].start_ms;
    let later = dir.path().join(format!("{split_ms}-them.wav"));
    copy_from(Path::new(MEETING), &later, split_ms);
    let split = [
        Part {
            offset_ms: 0,
            path: PathBuf::from(MEETING),
        },
        Part {
            offset_ms: split_ms,
            path: later,
        },
    ];
    let model = model();
    let lines = lines(&turns);
    assert_eq!(
        group_lines(&model, &split, &lines, DEFAULT_THRESHOLD).unwrap(),
        group_lines(&model, &whole, &lines, DEFAULT_THRESHOLD).unwrap()
    );
}

#[test]
fn leaves_lines_outside_every_part_ungrouped() {
    let turns = turns();
    let parts = [Part {
        offset_ms: 0,
        path: PathBuf::from(MEETING),
    }];
    let mut lines = lines(&turns[..2]);
    lines.push(Line {
        start_ms: 600_000,
        end_ms: 603_000,
    });
    let groups = group_lines(&model(), &parts, &lines, DEFAULT_THRESHOLD).unwrap();
    assert!(groups[0].is_some() && groups[1].is_some());
    assert_eq!(groups[2], None);
}

#[test]
fn leaves_a_line_too_short_to_embed_ungrouped() {
    let turns = turns();
    let parts = [Part {
        offset_ms: 0,
        path: PathBuf::from(MEETING),
    }];
    let mut lines = lines(&turns[..2]);
    lines.push(Line {
        start_ms: turns[2].start_ms,
        end_ms: turns[2].start_ms,
    });
    let groups = group_lines(&model(), &parts, &lines, DEFAULT_THRESHOLD).unwrap();
    assert_eq!(groups[2], None);
}

fn copy_from(source: &Path, target: &Path, from_ms: i64) {
    let mut reader = hound::WavReader::open(source).unwrap();
    let spec = reader.spec();
    let skip = (from_ms * i64::from(spec.sample_rate) / 1000) as usize;
    let mut writer = hound::WavWriter::create(target, spec).unwrap();
    for sample in reader.samples::<i16>().skip(skip) {
        writer.write_sample(sample.unwrap()).unwrap();
    }
    writer.finalize().unwrap();
}
