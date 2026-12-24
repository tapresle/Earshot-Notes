use serde::Serialize;

use crate::store::TranscriptSegment;

pub const BEFORE_CLICK_MS: i64 = 30_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mark {
    pub id: i64,
    pub from_ms: i64,
    pub to_ms: i64,
}

impl Mark {
    pub fn at(id: i64, click_ms: i64) -> Self {
        Mark {
            id,
            from_ms: (click_ms - BEFORE_CLICK_MS).max(0),
            to_ms: click_ms,
        }
    }

    pub fn covers(&self, segment: &TranscriptSegment) -> bool {
        segment.start_ms <= self.to_ms && segment.end_ms > self.from_ms
    }
}

pub fn is_marked(marks: &[Mark], segment: &TranscriptSegment) -> bool {
    marks.iter().any(|mark| mark.covers(segment))
}

#[cfg(test)]
mod tests;
