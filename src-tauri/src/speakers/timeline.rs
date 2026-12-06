use std::collections::BTreeMap;

use super::tiles::Speaking;

pub const LAG_MS: i64 = 1200;
pub const HOLD_MS: i64 = 1500;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Mark {
    Name(String),
    Conflict,
}

#[derive(Debug, Default)]
pub struct Timeline {
    readings: Vec<(i64, Mark)>,
}

impl Timeline {
    pub fn push(&mut self, at_ms: i64, speaking: Speaking) {
        let mark = match speaking {
            Speaking::Other(name) => Mark::Name(name),
            Speaking::Me | Speaking::Unclear => Mark::Conflict,
            Speaking::Nobody => return,
        };
        let at = self.readings.partition_point(|(t, _)| *t <= at_ms);
        self.readings.insert(at, (at_ms, mark));
    }

    pub fn name_for(&self, start_ms: i64, end_ms: i64) -> Option<String> {
        let duration = end_ms - start_ms;
        if duration <= 0 {
            return None;
        }
        let first = self
            .readings
            .partition_point(|(at, _)| *at <= start_ms + LAG_MS - HOLD_MS);
        let last = self
            .readings
            .partition_point(|(at, _)| *at < end_ms + LAG_MS);
        let mut spans: BTreeMap<&Mark, Vec<(i64, i64)>> = BTreeMap::new();
        for (at, mark) in &self.readings[first..last] {
            let from = (at - LAG_MS).max(start_ms);
            let to = (at - LAG_MS + HOLD_MS).min(end_ms);
            if from < to {
                spans.entry(mark).or_default().push((from, to));
            }
        }
        let covered: Vec<(&Mark, i64)> = spans
            .into_iter()
            .map(|(mark, spans)| (mark, union_length(spans)))
            .collect();
        let (best, most) = covered
            .iter()
            .filter(|(mark, _)| matches!(mark, Mark::Name(_)))
            .max_by_key(|(_, length)| *length)?;
        let others_small = covered
            .iter()
            .filter(|(mark, _)| mark != best)
            .all(|(_, length)| length * 5 < duration);
        match best {
            Mark::Name(name) if most * 2 > duration && others_small => Some(name.clone()),
            _ => None,
        }
    }
}

fn union_length(mut spans: Vec<(i64, i64)>) -> i64 {
    spans.sort_unstable();
    let mut total = 0;
    let mut open: Option<(i64, i64)> = None;
    for (from, to) in spans {
        open = match open {
            Some((start, end)) if from <= end => Some((start, end.max(to))),
            Some((start, end)) => {
                total += end - start;
                Some((from, to))
            }
            None => Some((from, to)),
        };
    }
    total + open.map_or(0, |(start, end)| end - start)
}

#[cfg(test)]
mod tests {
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
}
