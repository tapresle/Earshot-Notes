use rusqlite::{Connection, params};

use super::transcript::{NewSegment, Source, TranscriptSegment, insert_segment};
use super::vocabulary::vocabulary;
use super::{Store, StoreError};
use crate::transcribe::echo::{WINDOW_MS, is_echo, without_echo};
use crate::vocabulary::Vocabulary;

#[derive(Debug, Default, PartialEq)]
pub struct Saved {
    pub segment: Option<TranscriptSegment>,
    pub removed: Vec<i64>,
    pub updated: Vec<TranscriptSegment>,
}

impl Store {
    pub fn insert_transcribed_segment(&self, mut segment: NewSegment) -> Result<Saved, StoreError> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let vocabulary = vocabulary(&tx)?;

        let saved = match segment.source {
            Source::Me => {
                let theirs =
                    participant_lines(&tx, segment.meeting_id, segment.start_ms, segment.end_ms)?;
                let theirs = as_refs(&theirs);
                let whole = vocabulary.apply(&segment.text).into_owned();
                let heard = without_echo(&segment.text, &theirs).unwrap_or(segment.text);
                let (text, heard) = corrected(&vocabulary, heard);
                if is_echo(&whole, &theirs) || text.trim().is_empty() {
                    log::debug!(
                        "dropped an echo for meeting {} at {} ms",
                        segment.meeting_id,
                        segment.start_ms
                    );
                    Saved::default()
                } else {
                    segment.text = text;
                    Saved {
                        segment: Some(insert_segment(&tx, segment, heard.as_deref())?),
                        ..Saved::default()
                    }
                }
            }
            Source::Them => {
                let (text, heard) = corrected(&vocabulary, std::mem::take(&mut segment.text));
                segment.text = text;
                let saved = insert_segment(&tx, segment, heard.as_deref())?;
                let (removed, updated) = remove_echoes_of(&tx, &vocabulary, &saved)?;
                Saved {
                    segment: Some(saved),
                    removed,
                    updated,
                }
            }
        };
        tx.commit()?;
        Ok(saved)
    }
}

pub(super) fn corrected(vocabulary: &Vocabulary, heard: String) -> (String, Option<String>) {
    let text = vocabulary.apply(&heard).into_owned();
    let heard = (text != heard).then_some(heard);
    (text, heard)
}

fn remove_echoes_of(
    conn: &Connection,
    vocabulary: &Vocabulary,
    theirs: &TranscriptSegment,
) -> Result<(Vec<i64>, Vec<TranscriptSegment>), StoreError> {
    let (mut removed, mut updated) = (Vec::new(), Vec::new());
    for (mut segment, heard) in your_unedited_lines_near(conn, theirs)? {
        let participants =
            participant_lines(conn, theirs.meeting_id, segment.start_ms, segment.end_ms)?;
        let participants = as_refs(&participants);
        let stripped = without_echo(heard.as_deref().unwrap_or(&segment.text), &participants);
        let (text, heard) = match stripped {
            Some(stripped) => corrected(vocabulary, stripped),
            None => (segment.text.clone(), heard),
        };
        if is_echo(&segment.text, &participants) || text.trim().is_empty() {
            conn.execute(
                "DELETE FROM transcript_segments WHERE id = ?1",
                [segment.id],
            )?;
            log::debug!(
                "removed an echo for meeting {} at {} ms",
                theirs.meeting_id,
                segment.start_ms
            );
            removed.push(segment.id);
        } else if text != segment.text {
            conn.execute(
                "UPDATE transcript_segments SET text = ?2, heard_text = ?3 WHERE id = ?1",
                params![segment.id, text, heard],
            )?;
            log::debug!(
                "removed echo inside a segment for meeting {} at {} ms",
                theirs.meeting_id,
                segment.start_ms
            );
            segment.text = text;
            updated.push(segment);
        }
    }
    Ok((removed, updated))
}

fn your_unedited_lines_near(
    conn: &Connection,
    theirs: &TranscriptSegment,
) -> Result<Vec<(TranscriptSegment, Option<String>)>, StoreError> {
    let mut stmt = conn.prepare(
        "SELECT id, start_ms, end_ms, text, heard_text, language FROM transcript_segments
         WHERE meeting_id = ?1 AND source = 'me' AND edited = 0
           AND start_ms <= ?3 AND end_ms >= ?2
         ORDER BY start_ms, id",
    )?;
    let lines = stmt
        .query_map(
            params![
                theirs.meeting_id,
                theirs.start_ms - WINDOW_MS,
                theirs.end_ms + WINDOW_MS
            ],
            |row| {
                let segment = TranscriptSegment {
                    id: row.get(0)?,
                    meeting_id: theirs.meeting_id,
                    source: Source::Me,
                    start_ms: row.get(1)?,
                    end_ms: row.get(2)?,
                    text: row.get(3)?,
                    language: row.get(5)?,
                    speaker: None,
                    edited: false,
                };
                Ok((segment, row.get::<_, Option<String>>(4)?))
            },
        )?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(lines)
}

fn participant_lines(
    conn: &Connection,
    meeting_id: i64,
    start_ms: i64,
    end_ms: i64,
) -> Result<Vec<String>, StoreError> {
    let mut stmt = conn.prepare(
        "SELECT text FROM transcript_segments
         WHERE meeting_id = ?1 AND source = 'them' AND start_ms <= ?3 AND end_ms >= ?2
         ORDER BY start_ms, id",
    )?;
    let lines = stmt
        .query_map(
            params![meeting_id, start_ms - WINDOW_MS, end_ms + WINDOW_MS],
            |row| row.get(0),
        )?
        .collect::<Result<_, _>>()?;
    Ok(lines)
}

fn as_refs(lines: &[String]) -> Vec<&str> {
    lines.iter().map(String::as_str).collect()
}

#[cfg(test)]
mod tests;
