mod excerpt;
mod matches;

pub use excerpt::ExcerptPiece;
pub use matches::{Match, MeetingMatches, Place};

use super::meetings::{MeetingFilter, NewestBy};
use super::summaries::IS_NEWEST_SUMMARY;
use super::{HeldBetween, MeetingCursor, MeetingPage, Store, StoreError};

pub const MAX_SEARCH_WORDS: usize = 8;

pub fn search_words(query: &str) -> impl Iterator<Item = &str> {
    query
        .split_whitespace()
        .filter(|word| word.chars().any(char::is_alphanumeric))
}

fn terms(query: &str) -> Vec<String> {
    search_words(query)
        .take(MAX_SEARCH_WORDS)
        .map(|word| format!("\"{}\"*", word.replace('"', "\"\"")))
        .collect()
}

pub(super) fn meeting_contains(placeholder: &str) -> String {
    format!(
        "AND m.id IN (
             SELECT rowid FROM meetings_fts WHERE meetings_fts MATCH {placeholder}
             UNION
             SELECT rowid FROM notes_fts WHERE notes_fts MATCH {placeholder}
             UNION
             SELECT s.meeting_id FROM transcript_fts
             JOIN transcript_segments s ON s.id = transcript_fts.rowid
             WHERE transcript_fts MATCH {placeholder}
             UNION
             SELECT s.meeting_id FROM summaries_fts
             JOIN summaries s ON s.id = summaries_fts.rowid
             WHERE summaries_fts MATCH {placeholder} AND {IS_NEWEST_SUMMARY}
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
        let filter = MeetingFilter {
            every_term: terms(query),
            ..MeetingFilter::default()
        };
        self.page_with_matches(&filter, after, limit)
    }

    pub fn find_held_meetings(
        &self,
        query: &str,
        held: HeldBetween,
        after: Option<MeetingCursor>,
        limit: u32,
    ) -> Result<MeetingPage, StoreError> {
        let filter = MeetingFilter {
            newest_by: NewestBy::Held,
            every_term: terms(query),
            held,
        };
        self.page_with_matches(&filter, after, limit)
    }

    fn page_with_matches(
        &self,
        filter: &MeetingFilter,
        after: Option<MeetingCursor>,
        limit: u32,
    ) -> Result<MeetingPage, StoreError> {
        let mut page = self.page_of_meetings(filter, after, limit)?;
        let meeting_ids: Vec<i64> = page.meetings.iter().map(|meeting| meeting.id).collect();
        page.matches = self.best_matches(&meeting_ids, &filter.every_term)?;
        Ok(page)
    }
}

#[cfg(test)]
mod tests;
