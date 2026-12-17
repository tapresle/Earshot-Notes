use super::meetings::MeetingFilter;
use super::{MeetingCursor, MeetingPage, Store, StoreError};

const MAX_TERMS: usize = 8;

fn terms(query: &str) -> Vec<String> {
    query
        .split_whitespace()
        .filter(|word| word.chars().any(char::is_alphanumeric))
        .take(MAX_TERMS)
        .map(|word| format!("\"{}\"*", word.replace('"', "\"\"")))
        .collect()
}

pub(super) fn matches(placeholder: &str) -> String {
    format!(
        "AND m.id IN (
             SELECT rowid FROM meetings_fts WHERE meetings_fts MATCH {placeholder}
             UNION
             SELECT rowid FROM notes_fts WHERE notes_fts MATCH {placeholder}
             UNION
             SELECT s.meeting_id FROM transcript_fts
             JOIN transcript_segments s ON s.id = transcript_fts.rowid
             WHERE transcript_fts MATCH {placeholder}
         )"
    )
}

impl Store {
    pub fn search_meetings(
        &self,
        query: &str,
        after: Option<MeetingCursor>,
        limit: u32,
    ) -> Result<MeetingPage, StoreError> {
        self.page_of_meetings(
            &MeetingFilter::MatchingEveryTerm(terms(query)),
            after,
            limit,
        )
    }
}

#[cfg(test)]
mod tests;
