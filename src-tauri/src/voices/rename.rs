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
mod tests {
    use super::*;
    use crate::store::{NewSegment, Source};

    fn store_with_line(speaker: &str) -> (Store, i64) {
        let store = Store::open_in_memory().unwrap();
        let meeting = store.create_meeting("Sync").unwrap();
        store
            .insert_segment(NewSegment {
                meeting_id: meeting.id,
                source: Source::Them,
                start_ms: 0,
                end_ms: 1_000,
                text: "Hello there.".into(),
                language: None,
                speaker: Some(speaker.into()),
            })
            .unwrap();
        (store, meeting.id)
    }

    #[test]
    fn returns_the_renamed_lines_with_the_trimmed_name() {
        let (store, meeting_id) = store_with_line("Speaker 1");
        let renamed = rename_speaker(&store, meeting_id, "Speaker 1", "  Cy Park ").unwrap();
        assert_eq!(renamed.len(), 1);
        assert_eq!(renamed[0].speaker.as_deref(), Some("Cy Park"));
    }

    #[test]
    fn refuses_an_empty_name() {
        let (store, meeting_id) = store_with_line("Speaker 1");
        assert!(matches!(
            rename_speaker(&store, meeting_id, "Speaker 1", "   "),
            Err(RenameError::Empty)
        ));
    }

    #[test]
    fn refuses_a_name_that_is_too_long() {
        let (store, meeting_id) = store_with_line("Speaker 1");
        let longest = "a".repeat(MAX_NAME_CHARS);
        assert!(rename_speaker(&store, meeting_id, "Speaker 1", &longest).is_ok());
        assert!(matches!(
            rename_speaker(
                &store,
                meeting_id,
                &longest,
                &"a".repeat(MAX_NAME_CHARS + 1)
            ),
            Err(RenameError::TooLong)
        ));
    }

    #[test]
    fn changes_nothing_for_the_same_name() {
        let (store, meeting_id) = store_with_line("Speaker 1");
        assert!(
            rename_speaker(&store, meeting_id, "Speaker 1", "Speaker 1 ")
                .unwrap()
                .is_empty()
        );
        assert_eq!(store.voice_lines(meeting_id).unwrap().len(), 0);
    }
}
