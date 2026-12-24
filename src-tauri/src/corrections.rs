use crate::store::{Store, StoreError, TranscriptSegment};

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

pub fn edit_line(
    store: &Store,
    segment_id: i64,
    text: &str,
) -> Result<TranscriptSegment, CorrectionError> {
    Ok(store.edit_segment(segment_id, &one_line(text)?)?)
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
