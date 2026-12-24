use std::cmp::Reverse;
use std::collections::{BTreeMap, HashSet};
use std::ops::Range;

use rusqlite::{Connection, params};
use serde::Serialize;

use super::super::{Store, StoreError};
use super::excerpt::{ExcerptPiece, excerpt};
use super::{IS_NEWEST_SUMMARY, terms};

const MATCH_START: char = '\u{2}';
const MATCH_END: char = '\u{3}';

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Place {
    Notes,
    Summary,
    Transcript,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Match {
    pub place: Place,
    pub excerpt: Vec<ExcerptPiece>,
    pub passage: Option<String>,
    pub segment_id: Option<i64>,
    pub start_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingMatches {
    pub meeting_id: i64,
    pub total: usize,
    pub best: Match,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Position {
    place: Place,
    start_ms: i64,
    row_id: i64,
    line: usize,
}

#[derive(Debug, Default)]
struct MatchedLine {
    text: String,
    matched: Vec<Range<usize>>,
    words: usize,
}

type LinesByMeeting = BTreeMap<i64, BTreeMap<Position, MatchedLine>>;

struct IndexedRow {
    meeting_id: i64,
    row_id: i64,
    start_ms: i64,
    marked_text: String,
}

const MAX_MATCHES: usize = 50;

impl Store {
    pub fn meeting_matches(&self, meeting_id: i64, query: &str) -> Result<Vec<Match>, StoreError> {
        let mut lines = matched_lines(&self.conn(), &[meeting_id], &terms(query))?;
        let ranked = best_first(lines.remove(&meeting_id).unwrap_or_default());
        Ok(ranked.into_iter().take(MAX_MATCHES).map(to_match).collect())
    }

    pub(super) fn best_matches(
        &self,
        meeting_ids: &[i64],
        terms: &[String],
    ) -> Result<Vec<MeetingMatches>, StoreError> {
        let mut lines = matched_lines(&self.conn(), meeting_ids, terms)?;
        Ok(meeting_ids
            .iter()
            .filter_map(|&meeting_id| {
                let ranked = best_first(lines.remove(&meeting_id)?);
                Some(MeetingMatches {
                    meeting_id,
                    total: ranked.len(),
                    best: to_match(ranked.into_iter().next()?),
                })
            })
            .collect())
    }
}

fn matched_lines(
    conn: &Connection,
    meeting_ids: &[i64],
    terms: &[String],
) -> Result<LinesByMeeting, StoreError> {
    let mut lines = LinesByMeeting::new();
    for term in terms {
        for place in [Place::Notes, Place::Summary, Place::Transcript] {
            for row in rows_with(conn, place, term, meeting_ids)? {
                add_row(lines.entry(row.meeting_id).or_default(), place, &row);
            }
        }
    }
    Ok(lines)
}

fn rows_with(
    conn: &Connection,
    place: Place,
    term: &str,
    meeting_ids: &[i64],
) -> Result<Vec<IndexedRow>, StoreError> {
    let sql = match place {
        Place::Notes => {
            "SELECT s.meeting_id, s.meeting_id, 0, highlight(notes_fts, 0, ?3, ?4)
             FROM notes_fts JOIN notes s ON s.meeting_id = notes_fts.rowid
             WHERE notes_fts MATCH ?1"
        }
        Place::Summary => &format!(
            "SELECT s.meeting_id, s.id, 0, highlight(summaries_fts, 0, ?3, ?4)
             FROM summaries_fts JOIN summaries s ON s.id = summaries_fts.rowid
             WHERE summaries_fts MATCH ?1 AND {IS_NEWEST_SUMMARY}"
        ),
        Place::Transcript => {
            "SELECT s.meeting_id, s.id, s.start_ms, highlight(transcript_fts, 0, ?3, ?4)
             FROM transcript_fts JOIN transcript_segments s ON s.id = transcript_fts.rowid
             WHERE transcript_fts MATCH ?1"
        }
    };
    let on_these_meetings = "AND s.meeting_id IN (SELECT value FROM json_each(?2))";
    let rows = conn
        .prepare_cached(&format!("{sql} {on_these_meetings}"))?
        .query_map(
            params![
                term,
                serde_json::json!(meeting_ids).to_string(),
                MATCH_START.to_string(),
                MATCH_END.to_string()
            ],
            |row| {
                Ok(IndexedRow {
                    meeting_id: row.get(0)?,
                    row_id: row.get(1)?,
                    start_ms: row.get(2)?,
                    marked_text: row.get(3)?,
                })
            },
        )?
        .collect::<Result<_, _>>()?;
    Ok(rows)
}

fn add_row(lines: &mut BTreeMap<Position, MatchedLine>, place: Place, row: &IndexedRow) {
    let marked_lines = match place {
        Place::Transcript => vec![row.marked_text.as_str()],
        Place::Notes | Place::Summary => row.marked_text.split('\n').collect(),
    };
    for (line, marked) in marked_lines.into_iter().enumerate() {
        let (text, matched) = without_marks(marked);
        if matched.is_empty() {
            continue;
        }
        let position = Position {
            place,
            start_ms: row.start_ms,
            row_id: row.row_id,
            line,
        };
        let found = lines.entry(position).or_default();
        found.text = text;
        found.matched.extend(matched);
        found.words += 1;
    }
}

fn without_marks(marked: &str) -> (String, Vec<Range<usize>>) {
    let mut text = String::with_capacity(marked.len());
    let mut matched = Vec::new();
    let mut open = None;
    for character in marked.chars() {
        match character {
            MATCH_START => open = Some(text.len()),
            MATCH_END => matched.push(open.take().unwrap_or(0)..text.len()),
            _ => text.push(character),
        }
    }
    if let Some(start) = open {
        matched.push(start..text.len());
    }
    matched.retain(|range| !range.is_empty());
    (text, matched)
}

fn best_first(lines: BTreeMap<Position, MatchedLine>) -> Vec<(Position, MatchedLine)> {
    let mut written = HashSet::new();
    let mut ranked: Vec<_> = lines
        .into_iter()
        .filter(|(position, line)| {
            position.place == Place::Transcript
                || written.insert((position.place, line.text.clone()))
        })
        .collect();
    ranked.sort_by_key(|(_, line)| Reverse(line.words));
    ranked
}

fn to_match((position, line): (Position, MatchedLine)) -> Match {
    let matched = merged(line.matched);
    let in_transcript = position.place == Place::Transcript;
    Match {
        place: position.place,
        excerpt: match in_transcript {
            true => excerpt(&line.text, &matched),
            false => excerpt_of_markdown(&line.text, &matched),
        },
        passage: (position.place == Place::Notes).then_some(line.text),
        segment_id: in_transcript.then_some(position.row_id),
        start_ms: in_transcript.then_some(position.start_ms),
    }
}

fn merged(mut ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    ranges.sort_by_key(|range| (range.start, range.end));
    let mut merged: Vec<Range<usize>> = Vec::with_capacity(ranges.len());
    for range in ranges {
        match merged.last_mut() {
            Some(last) if range.start < last.end => last.end = last.end.max(range.end),
            _ => merged.push(range),
        }
    }
    merged
}

fn excerpt_of_markdown(line: &str, matched: &[Range<usize>]) -> Vec<ExcerptPiece> {
    let text = line.trim_start_matches([' ', '\t', '#', '>', '-', '*', '+']);
    let markup = line.len() - text.len();
    let matched: Vec<Range<usize>> = matched
        .iter()
        .map(|range| range.start.saturating_sub(markup)..range.end.saturating_sub(markup))
        .filter(|range| !range.is_empty())
        .collect();
    let mut pieces = excerpt(text, &matched);
    for piece in &mut pieces {
        piece.text = piece.text.replace("**", "").replace('`', "");
    }
    pieces.retain(|piece| !piece.text.is_empty());
    pieces
}

#[cfg(test)]
mod tests;
