mod lesson;

use serde::Serialize;

use crate::store::{EditedSegment, Store, StoreError, TranscriptSegment};
use lesson::{Lesson, lesson};

pub const MAX_LINE_CHARS: usize = 2_000;

#[derive(Debug, thiserror::Error)]
pub enum CorrectionError {
    #[error("type what was said")]
    Empty,
    #[error("use at most {MAX_LINE_CHARS} characters")]
    TooLong,
    #[error(transparent)]
    Store(#[from] StoreError),
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditedLine {
    pub line: TranscriptSegment,
    pub offer: Option<Offer>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Offer {
    Learn {
        term: String,
        heard_as: String,
        lines: usize,
        meetings: usize,
    },
    Blocked {
        term: String,
        heard_as: String,
        reason: String,
    },
}

pub fn edit_line(
    store: &Store,
    segment_id: i64,
    text: &str,
) -> Result<EditedLine, CorrectionError> {
    let edit = store.edit_segment(segment_id, &one_line(text)?)?;
    let offer = offer(store, &edit).unwrap_or_else(|error| {
        log::error!("couldn't check what an edit teaches the vocabulary: {error}");
        None
    });
    Ok(EditedLine {
        line: edit.segment,
        offer,
    })
}

fn offer(store: &Store, edit: &EditedSegment) -> Result<Option<Offer>, StoreError> {
    let Some(Lesson { term, heard_as }) = lesson(&edit.previous, &edit.heard, &edit.segment.text)
    else {
        return Ok(None);
    };
    let vocabulary = store.vocabulary()?;
    match vocabulary.with_mishearing(&term, &heard_as) {
        Ok(taught) if taught == vocabulary => Ok(None),
        Ok(taught) => {
            let effect = store.vocabulary_effect(&taught)?;
            Ok(Some(Offer::Learn {
                term,
                heard_as,
                lines: effect.lines,
                meetings: effect.meetings,
            }))
        }
        Err(error) => Ok(Some(Offer::Blocked {
            term,
            heard_as,
            reason: error.to_string(),
        })),
    }
}

fn one_line(text: &str) -> Result<String, CorrectionError> {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.is_empty() {
        return Err(CorrectionError::Empty);
    }
    if line.chars().count() > MAX_LINE_CHARS {
        return Err(CorrectionError::TooLong);
    }
    Ok(line)
}

#[cfg(test)]
mod tests;
