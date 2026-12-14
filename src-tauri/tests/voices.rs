use std::collections::HashMap;
use std::path::{Path, PathBuf};

use earshot_lib::store::settings::NAME_ZOOM_SPEAKERS;
use earshot_lib::store::{NewSegment, Source, Store};
use earshot_lib::voices::job::set_grouping;
use earshot_lib::voices::live::LineEmbedder;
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

fn store_grouping_voices() -> Store {
    let store = Store::open_in_memory().unwrap();
    store.set_switch(NAME_ZOOM_SPEAKERS, true).unwrap();
    set_grouping(&store, true).unwrap();
    store
}

fn first_turn_samples() -> (Vec<f32>, i64) {
    let turns = turns();
    let mut reader = hound::WavReader::open(MEETING).unwrap();
    let rate = i64::from(reader.spec().sample_rate);
    let samples: Vec<f32> = reader
        .samples::<i16>()
        .skip((turns[0].start_ms * rate / 1000) as usize)
        .take(((turns[0].end_ms - turns[0].start_ms) * rate / 1000) as usize)
        .map(|s| f32::from(s.unwrap()) / 32768.0)
        .collect();
    (samples, turns[0].start_ms)
}

fn them_line(store: &Store, start_ms: i64) -> (i64, i64) {
    let meeting = store.create_meeting("Sync").unwrap();
    let id = store
        .insert_segment(NewSegment {
            meeting_id: meeting.id,
            source: Source::Them,
            start_ms,
            end_ms: start_ms + 4_000,
            text: "Good morning, everyone.".into(),
            language: None,
            speaker: None,
        })
        .unwrap()
        .id;
    (meeting.id, id)
}

#[test]
fn embeds_each_line_while_grouping_is_on() {
    let store = store_grouping_voices();
    let (samples, start_ms) = first_turn_samples();
    let (meeting_id, segment_id) = them_line(&store, start_ms);
    let mut embedder = LineEmbedder::new(PathBuf::from(MODEL));
    embedder.on_line(&store, segment_id, &samples);
    assert_eq!(store.voice_lines(meeting_id).unwrap().len(), 1);
}

#[test]
fn embeds_nothing_while_grouping_is_off() {
    let store = Store::open_in_memory().unwrap();
    let (samples, start_ms) = first_turn_samples();
    let (meeting_id, segment_id) = them_line(&store, start_ms);
    let mut embedder = LineEmbedder::new(PathBuf::from(MODEL));
    embedder.on_line(&store, segment_id, &samples);
    assert!(store.voice_lines(meeting_id).unwrap().is_empty());
}

#[test]
fn embeds_nothing_before_the_model_is_downloaded() {
    let store = store_grouping_voices();
    let (samples, start_ms) = first_turn_samples();
    let (meeting_id, segment_id) = them_line(&store, start_ms);
    let dir = tempfile::tempdir().unwrap();
    let mut embedder = LineEmbedder::new(dir.path().join("missing.onnx"));
    embedder.on_line(&store, segment_id, &samples);
    assert!(store.voice_lines(meeting_id).unwrap().is_empty());
}
