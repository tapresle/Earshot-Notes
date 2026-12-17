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
mod tests;
