use std::ops::Range;

use super::retrieve::{Doc, Selection};
use super::timeframe::MeetingTimeframe;
use crate::store::TranscriptSegment;

const MIN_TIMEFRAME_MS: i64 = 60_000;
const MAX_TIMEFRAME_MS: i64 = 10 * 60_000;

pub struct TimeWindow {
    bounds: Range<i64>,
    anchor: i64,
}

impl TimeWindow {
    pub fn for_transcript(timeframe: MeetingTimeframe, segments: &[TranscriptSegment]) -> Self {
        let end = segments
            .iter()
            .map(|segment| segment.end_ms)
            .max()
            .unwrap_or(0)
            .max(0);
        let width = (end / 4).clamp(MIN_TIMEFRAME_MS, MAX_TIMEFRAME_MS).min(end);
        let (start, anchor) = match timeframe {
            MeetingTimeframe::Opening => (0, 0),
            MeetingTimeframe::Middle => ((end - width) / 2, end / 2),
            MeetingTimeframe::Closing => (end - width, end),
        };
        Self {
            bounds: start..start + width,
            anchor,
        }
    }

    pub fn segments_inside(&self, segments: &[TranscriptSegment]) -> Vec<usize> {
        (0..segments.len())
            .filter(|&i| {
                let segment = &segments[i];
                segment.start_ms < self.bounds.end
                    && (segment.start_ms >= self.bounds.start || segment.end_ms > self.bounds.start)
            })
            .collect()
    }

    pub fn nearest_that_fit(
        &self,
        segments: &[TranscriptSegment],
        budget: usize,
        cost: &mut dyn FnMut(Doc) -> usize,
    ) -> Selection {
        let mut nearest = self.segments_inside(segments);
        nearest.sort_by_key(|&i| segments[i].start_ms.abs_diff(self.anchor));
        let mut remaining = budget;
        let mut chosen = Vec::new();
        for index in nearest {
            if remaining == 0 {
                break;
            }
            if let Some(left) = remaining.checked_sub(cost(Doc::Segment(index))) {
                remaining = left;
                chosen.push(index);
            }
        }
        chosen.sort_unstable();
        Selection {
            passages: Vec::new(),
            segments: chosen,
        }
    }
}
