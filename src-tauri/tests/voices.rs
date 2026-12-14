use std::collections::HashMap;
use std::path::{Path, PathBuf};

use earshot_lib::store::settings::NAME_ZOOM_SPEAKERS;
use earshot_lib::store::{NewSegment, Source, Store};
use earshot_lib::voices::cluster::average_linkage;
use earshot_lib::voices::job::{Outcome, group_meeting, set_grouping};
use earshot_lib::voices::live::LineEmbedder;
use earshot_lib::voices::{DEFAULT_THRESHOLD, VoiceModel};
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

fn meeting_samples() -> (Vec<f32>, i64) {
    let mut reader = hound::WavReader::open(MEETING).unwrap();
    let rate = i64::from(reader.spec().sample_rate);
    let samples = reader
        .samples::<i16>()
        .map(|s| f32::from(s.unwrap()) / 32768.0)
        .collect();
    (samples, rate)
}

fn slice<'a>(samples: &'a [f32], rate: i64, turn: &Turn) -> &'a [f32] {
    let at = |ms: i64| ((ms * rate / 1000) as usize).min(samples.len());
    &samples[at(turn.start_ms)..at(turn.end_ms)]
}

fn model() -> VoiceModel {
    VoiceModel::load(Path::new(MODEL)).unwrap()
}

fn correct_turns(turns: &[Turn], groups: &[usize]) -> usize {
    let mut votes: HashMap<&str, HashMap<usize, usize>> = HashMap::new();
    for (turn, group) in turns.iter().zip(groups) {
        *votes
            .entry(&turn.speaker)
            .or_default()
            .entry(*group)
            .or_default() += 1;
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
    let (samples, rate) = meeting_samples();
    let model = model();
    let embeddings: Vec<Vec<f32>> = turns
        .iter()
        .map(|turn| model.embed(slice(&samples, rate, turn)).unwrap().unwrap())
        .collect();
    let groups = average_linkage(&embeddings, DEFAULT_THRESHOLD);
    let correct = correct_turns(&turns, &groups);
    assert!(
        correct >= MIN_CORRECT_TURNS,
        "{correct} of {} turns correct: {groups:?}",
        turns.len()
    );
}

#[test]
fn names_a_voice_from_the_call_app_after_a_stop() {
    let turns = turns();
    let (samples, rate) = meeting_samples();
    let store = store_grouping_voices();
    let meeting = store.create_meeting("Sync").unwrap();
    let named = &turns[0].speaker;
    let mut zoom_names = 0;
    let mut embedder = LineEmbedder::new(PathBuf::from(MODEL));
    let mut ids = Vec::new();
    for turn in &turns {
        let speaker = (turn.speaker == *named && zoom_names < 2).then(|| {
            zoom_names += 1;
            "Ava Stone".to_owned()
        });
        let id = store
            .insert_segment(NewSegment {
                meeting_id: meeting.id,
                source: Source::Them,
                start_ms: turn.start_ms,
                end_ms: turn.end_ms,
                text: "Good morning, everyone.".into(),
                language: None,
                speaker,
            })
            .unwrap()
            .id;
        embedder.on_line(&store, id, slice(&samples, rate, turn));
        ids.push(id);
    }
    assert!(matches!(
        group_meeting(&store, true, meeting.id).unwrap(),
        Outcome::Grouped(_)
    ));
    let speakers: HashMap<i64, Option<String>> = store
        .list_segments(meeting.id)
        .unwrap()
        .into_iter()
        .map(|s| (s.id, s.speaker))
        .collect();
    let (theirs, others): (Vec<_>, Vec<_>) = turns
        .iter()
        .zip(&ids)
        .partition(|(turn, _)| turn.speaker == *named);
    let named_lines = theirs
        .iter()
        .filter(|(_, id)| speakers[id].as_deref() == Some("Ava Stone"))
        .count();
    assert!(
        named_lines * 2 > theirs.len(),
        "{named_lines} of {} lines named",
        theirs.len()
    );
    assert!(others.iter().all(|(_, id)| {
        speakers[id]
            .as_deref()
            .is_some_and(|label| label.starts_with("Speaker "))
    }));
}

fn store_grouping_voices() -> Store {
    let store = Store::open_in_memory().unwrap();
    store.set_switch(NAME_ZOOM_SPEAKERS, true).unwrap();
    set_grouping(&store, true).unwrap();
    store
}

fn first_turn_samples() -> (Vec<f32>, i64) {
    let turns = turns();
    let (samples, rate) = meeting_samples();
    (slice(&samples, rate, &turns[0]).to_vec(), turns[0].start_ms)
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

#[test]
fn embeds_nothing_for_a_line_too_short_to_embed() {
    let store = store_grouping_voices();
    let (meeting_id, segment_id) = them_line(&store, 0);
    let mut embedder = LineEmbedder::new(PathBuf::from(MODEL));
    embedder.on_line(&store, segment_id, &[]);
    assert!(store.voice_lines(meeting_id).unwrap().is_empty());
}
