use crate::store::{Store, StoreError, Summary};

#[derive(Debug, thiserror::Error)]
pub enum EditError {
    #[error("a summary can't be empty")]
    Empty,
    #[error(transparent)]
    Store(#[from] StoreError),
}

pub fn edit_summary(
    store: &Store,
    meeting_id: i64,
    summary_id: i64,
    text: &str,
) -> Result<Summary, EditError> {
    if text.trim().is_empty() {
        return Err(EditError::Empty);
    }
    Ok(store.edit_summary(meeting_id, summary_id, text)?)
}

#[cfg(test)]
mod tests;
