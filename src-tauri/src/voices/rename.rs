use std::collections::HashSet;

use crate::store::{Store, StoreError, TranscriptSegment};

pub const MAX_NAME_CHARS: usize = 100;

#[derive(Debug, thiserror::Error)]
pub enum RenameError {
    #[error("type a name")]
    Empty,
    #[error("use a name of at most {MAX_NAME_CHARS} characters")]
    TooLong,
    #[error(transparent)]
    Store(#[from] StoreError),
}

pub fn rename_speaker(
    store: &Store,
    meeting_id: i64,
    from: &str,
    to: &str,
) -> Result<Vec<TranscriptSegment>, RenameError> {
    let to = to.trim();
    if to.is_empty() {
        return Err(RenameError::Empty);
    }
    if to.chars().count() > MAX_NAME_CHARS {
        return Err(RenameError::TooLong);
    }
    if to == from {
        return Ok(Vec::new());
    }
    let ids: HashSet<i64> = store
        .rename_speaker(meeting_id, from, to)?
        .into_iter()
        .collect();
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(store
        .list_segments(meeting_id)?
        .into_iter()
        .filter(|segment| ids.contains(&segment.id))
        .collect())
}

#[cfg(test)]
mod tests;
