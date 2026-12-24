use std::cmp::Reverse;

use super::label::LABEL;
use crate::llm::template::Message;
use crate::marks::Mark;
use crate::store::TranscriptSegment;

pub const MARKED_RULE: &str = "- Lines that start with [IMPORTANT] are what the note-taker marked during the meeting as mattering most. Cover what those lines say, with their specifics, under the topic they belong to. Keep everything you would write without the marks too.
- Never add a heading or a section for the marked lines, and never write [IMPORTANT] in the notes. When a marked line is only small talk, a greeting, or an unfinished sentence, treat it like any other line.";

pub fn closest_to_clicks(segments: &[TranscriptSegment], marks: &[Mark]) -> Vec<usize> {
    let mut found: Vec<(i64, usize)> = segments
        .iter()
        .enumerate()
        .filter_map(|(index, segment)| {
            marks
                .iter()
                .filter(|mark| mark.covers(segment))
                .map(|mark| (mark.to_ms - segment.end_ms).max(0))
                .min()
                .map(|before_click_ms| (before_click_ms, index))
        })
        .collect();
    found.sort_by_key(|&(before_click_ms, index)| (before_click_ms, Reverse(index)));
    found.into_iter().map(|(_, index)| index).collect()
}

pub fn labeled(line: &str) -> String {
    format!("{LABEL} {line}")
}

pub fn with_rule(mut messages: Vec<Message>) -> Vec<Message> {
    messages[0].content.push('\n');
    messages[0].content.push_str(MARKED_RULE);
    messages
}

pub fn with_marked_lines(messages: Vec<Message>, lines: &[String]) -> Vec<Message> {
    let mut messages = with_rule(messages);
    messages[1].content.push_str(&format!(
        "\n\nThese are the lines the note-taker marked, word for word from the full transcript:\n<marked>\n{}\n</marked>",
        lines.join("\n")
    ));
    messages
}

#[cfg(test)]
mod tests;
