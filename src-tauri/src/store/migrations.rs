use rusqlite::Connection;

use super::StoreError;

const MIGRATIONS: &[&str] = &[
    include_str!("../../migrations/0001_meetings_and_notes.sql"),
    include_str!("../../migrations/0002_transcript_segments.sql"),
    include_str!("../../migrations/0003_summaries_and_models.sql"),
    include_str!("../../migrations/0004_meetings_page_index.sql"),
    include_str!("../../migrations/0005_meeting_search.sql"),
    include_str!("../../migrations/0006_transcript_heard_text.sql"),
    include_str!("../../migrations/0007_chat.sql"),
    include_str!("../../migrations/0008_transcript_speaker.sql"),
    include_str!("../../migrations/0009_voice_groups.sql"),
    include_str!("../../migrations/0010_meeting_ids.sql"),
    include_str!("../../migrations/0011_summary_search.sql"),
    include_str!("../../migrations/0012_transcript_edited.sql"),
    include_str!("../../migrations/0013_summary_edited.sql"),
    include_str!("../../migrations/0014_marks.sql"),
];

pub fn apply(conn: &mut Connection) -> Result<(), StoreError> {
    let current = version(conn)?;
    for (index, sql) in MIGRATIONS.iter().enumerate().skip(current as usize) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", index as i64 + 1)?;
        tx.commit()?;
    }
    Ok(())
}

pub fn require_current(conn: &Connection) -> Result<(), StoreError> {
    let found = version(conn)?;
    let needed = MIGRATIONS.len();
    if (found as usize) < needed {
        return Err(StoreError::SchemaTooOld { found, needed });
    }
    Ok(())
}

fn version(conn: &Connection) -> Result<i64, StoreError> {
    let found: i64 = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if found as usize > MIGRATIONS.len() {
        return Err(StoreError::SchemaTooNew {
            found,
            supported: MIGRATIONS.len(),
        });
    }
    Ok(found)
}

#[cfg(test)]
mod tests;
