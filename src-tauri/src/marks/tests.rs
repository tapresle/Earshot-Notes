use serde::Deserialize;

use super::*;
use crate::store::Source;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Line {
    start_ms: i64,
    end_ms: i64,
    marked: bool,
}

fn line(start_ms: i64, end_ms: i64) -> TranscriptSegment {
    TranscriptSegment {
        id: 1,
        meeting_id: 1,
        source: Source::Them,
        start_ms,
        end_ms,
        text: "We ship on Friday.".into(),
        language: None,
        speaker: None,
        edited: false,
    }
}

#[test]
fn covers_the_same_lines_as_the_window() {
    let shared: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/shared/marked-lines.json"
    ))
    .unwrap();
    let mark = Mark::at(1, 60_000);
    let lines: Vec<Line> = serde_json::from_value(shared["lines"].clone()).unwrap();

    assert_eq!(serde_json::to_value(mark).unwrap(), shared["mark"]);
    for Line {
        start_ms,
        end_ms,
        marked,
    } in lines
    {
        assert_eq!(
            mark.covers(&line(start_ms, end_ms)),
            marked,
            "{start_ms} to {end_ms}"
        );
    }
}

#[test]
fn a_mark_in_the_first_seconds_starts_at_the_start_of_the_meeting() {
    let mark = Mark::at(1, 5_000);

    assert_eq!((mark.from_ms, mark.to_ms), (0, 5_000));
}

#[test]
fn a_line_without_a_mark_is_not_marked() {
    assert!(!is_marked(&[], &line(0, 4_000)));
}
