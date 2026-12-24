use std::ops::Range;

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExcerptPiece {
    pub text: String,
    pub matched: bool,
}

const LENGTH: usize = 90;
const LENGTH_BEFORE_MATCH: usize = 30;

pub(super) fn excerpt(text: &str, matched: &[Range<usize>]) -> Vec<ExcerptPiece> {
    let Some(first) = matched.first() else {
        return Vec::new();
    };
    let start = start_near(text, first);
    let end = end_near(text, start, first);

    let mut pieces = Vec::new();
    if start > 0 {
        pieces.push(plain("…"));
    }
    let mut shown_to = start;
    for range in matched.iter().take_while(|range| range.end <= end) {
        pieces.push(plain(&text[shown_to..range.start]));
        pieces.push(ExcerptPiece {
            text: text[range.clone()].to_owned(),
            matched: true,
        });
        shown_to = range.end;
    }
    pieces.push(plain(&text[shown_to..end]));
    if end < text.len() {
        pieces.push(plain("…"));
    }
    pieces.retain(|piece| !piece.text.is_empty());
    pieces
}

fn plain(text: &str) -> ExcerptPiece {
    ExcerptPiece {
        text: text.to_owned(),
        matched: false,
    }
}

fn start_near(text: &str, first: &Range<usize>) -> usize {
    let before = &text[..first.start];
    let Some((cut, _)) = before.char_indices().rev().nth(LENGTH_BEFORE_MATCH) else {
        return 0;
    };
    match before[cut..].find(char::is_whitespace) {
        Some(space) => first.start - before[cut + space..].trim_start().len(),
        None => cut,
    }
}

fn end_near(text: &str, start: usize, first: &Range<usize>) -> usize {
    let Some((cut, _)) = text[start..].char_indices().nth(LENGTH) else {
        return text.len();
    };
    let cut = start + cut;
    if cut <= first.end {
        return first.end;
    }
    match text[first.end..cut].rfind(char::is_whitespace) {
        Some(space) => first.end + space,
        None => cut,
    }
}

#[cfg(test)]
mod tests;
