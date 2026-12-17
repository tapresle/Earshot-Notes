use super::*;

fn other(name: &str) -> Speaking {
    Speaking::Other(name.into())
}

fn every_second(timeline: &mut Timeline, from_ms: i64, to_ms: i64, speaking: Speaking) {
    for at in (from_ms..to_ms).step_by(1000) {
        timeline.push(at + LAG_MS, speaking.clone());
    }
}

#[test]
fn names_a_segment_one_person_covers() {
    let mut timeline = Timeline::default();
    every_second(&mut timeline, 10_000, 16_000, other("Ava Stone"));

    assert_eq!(timeline.name_for(10_000, 16_000), Some("Ava Stone".into()));
}

#[test]
fn allows_for_the_lag_of_the_highlight() {
    let mut timeline = Timeline::default();
    for at in [11_200, 12_200, 13_200] {
        timeline.push(at, other("Ava Stone"));
    }

    assert_eq!(timeline.name_for(10_000, 12_000), Some("Ava Stone".into()));
    assert_eq!(timeline.name_for(13_600, 15_000), None);
}

#[test]
fn names_nobody_when_the_name_covers_half_or_less() {
    let mut timeline = Timeline::default();
    every_second(&mut timeline, 10_000, 12_000, other("Ava Stone"));

    assert_eq!(timeline.name_for(10_000, 16_000), None);
}

#[test]
fn names_nobody_when_a_second_person_talks_in_the_segment() {
    let mut timeline = Timeline::default();
    every_second(&mut timeline, 10_000, 16_000, other("Ava Stone"));
    every_second(&mut timeline, 16_000, 20_000, other("Ben Ito"));

    assert_eq!(timeline.name_for(10_000, 20_000), None);
}

#[test]
fn keeps_the_name_when_the_next_speaker_only_clips_the_end() {
    let mut timeline = Timeline::default();
    every_second(&mut timeline, 10_000, 19_000, other("Ava Stone"));
    every_second(&mut timeline, 19_000, 25_000, other("Ben Ito"));

    assert_eq!(timeline.name_for(10_000, 19_500), Some("Ava Stone".into()));
}

#[test]
fn names_nobody_through_crosstalk() {
    let mut timeline = Timeline::default();
    every_second(&mut timeline, 10_000, 16_000, other("Ava Stone"));
    every_second(&mut timeline, 12_000, 15_000, Speaking::Unclear);

    assert_eq!(timeline.name_for(10_000, 16_000), None);
}

#[test]
fn counts_you_talking_as_crosstalk() {
    let mut timeline = Timeline::default();
    every_second(&mut timeline, 10_000, 16_000, other("Ava Stone"));
    every_second(&mut timeline, 12_000, 15_000, Speaking::Me);

    assert_eq!(timeline.name_for(10_000, 16_000), None);
}

#[test]
fn ignores_readings_where_nobody_speaks() {
    let mut timeline = Timeline::default();
    every_second(&mut timeline, 10_000, 16_000, other("Ava Stone"));
    every_second(&mut timeline, 10_000, 16_000, Speaking::Nobody);

    assert_eq!(timeline.name_for(10_000, 16_000), Some("Ava Stone".into()));
}

#[test]
fn keeps_readings_in_time_order_when_one_arrives_late() {
    let mut timeline = Timeline::default();
    for at in [50_200, 51_200, 52_200] {
        timeline.push(at, other("Ben Ito"));
    }
    for at in [12_200, 13_200, 14_200] {
        timeline.push(at, other("Ava Stone"));
    }

    assert_eq!(timeline.name_for(11_000, 14_000), Some("Ava Stone".into()));
    assert_eq!(timeline.name_for(49_000, 52_000), Some("Ben Ito".into()));
}

#[test]
fn names_nobody_for_an_empty_segment() {
    let mut timeline = Timeline::default();
    every_second(&mut timeline, 10_000, 16_000, other("Ava Stone"));

    assert_eq!(timeline.name_for(12_000, 12_000), None);
}

#[test]
fn measures_overlapping_spans_once() {
    assert_eq!(union_length(vec![(0, 10), (5, 15), (20, 25)]), 20);
    assert_eq!(union_length(Vec::new()), 0);
}
