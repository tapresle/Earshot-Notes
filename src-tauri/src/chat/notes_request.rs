use std::collections::HashSet;

use super::timeframe::without_period_phrases;
use super::words::{lowercase_words, terms};

const NOTES_REQUEST_WORDS: &str = "topics subjects items points list write jot down note noted \
    record call first last";

pub const FILLER_WORDS: &str = "anything something everything anyone someone everyone thing else other during earlier \
    later today far myself";

pub fn asks_about_notes(question: &str) -> bool {
    let words = lowercase_words(question);
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let names_the_notes = words
        .windows(2)
        .any(|pair| matches!(pair, ["my" | "the" | "meeting", "note" | "notes"]));
    let asks_for_notes_i_took = words.iter().any(|word| matches!(*word, "note" | "notes"))
        && words
            .windows(2)
            .any(|pair| matches!(pair, ["i", "take" | "took" | "taken" | "make" | "made"]));
    names_the_notes || asks_for_notes_i_took || asks_what_i_wrote(question)
}

pub fn says_notes_or_my_note(question: &str) -> bool {
    let words = lowercase_words(question);
    let names_one_note = words
        .windows(2)
        .any(|pair| pair[0] == "my" && pair[1] == "note");
    names_one_note || words.iter().any(|word| word == "notes")
}

pub fn asks_what_i_wrote(question: &str) -> bool {
    let words = lowercase_words(question);
    let words: Vec<&str> = words
        .iter()
        .map(String::as_str)
        .filter(|word| *word != "not")
        .collect();
    let says_i_noted = words.windows(2).any(|pair| pair == ["i", "noted"]);
    says_i_noted
        || words.windows(3).any(|words| {
            matches!(
                words,
                ["did", "i", "list" | "write" | "jot" | "note" | "record"]
                    | ["on" | "in", "my", "list"]
            )
        })
}

pub fn topic_of_notes_request(clause: &str) -> HashSet<String> {
    let request_words = terms(&[NOTES_REQUEST_WORDS, FILLER_WORDS].join(" "));
    let mut topic = terms(&without_period_phrases(clause));
    topic.retain(|word| !request_words.contains(word));
    topic
}

fn find_and(text: &str, from: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    (from..bytes.len().saturating_sub(4)).find(|&pos| {
        bytes[pos] == b' '
            && bytes[pos + 4] == b' '
            && bytes[pos + 1..pos + 4].eq_ignore_ascii_case(b"and")
    })
}

pub fn clauses(question: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    for comma_part in question.split(',') {
        let mut start = 0;
        while let Some(pos) = find_and(comma_part, start) {
            parts.push(&comma_part[start..pos]);
            start = pos + 5;
        }
        parts.push(&comma_part[start..]);
    }
    parts
}
