use std::collections::HashSet;

use rusqlite::params;

use super::{Store, StoreError};

#[derive(Debug, Clone, PartialEq)]
pub struct VoiceLine {
    pub segment_id: i64,
    pub speaker: Option<String>,
    pub voice_group: Option<i64>,
    pub embedding: Vec<f32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceLabel {
    pub segment_id: i64,
    pub group: i64,
    pub label: String,
}

impl Store {
    pub fn save_voice_embedding(
        &self,
        segment_id: i64,
        embedding: &[f32],
    ) -> Result<(), StoreError> {
        let bytes: Vec<u8> = embedding.iter().flat_map(|x| x.to_le_bytes()).collect();
        self.conn().execute(
            "INSERT OR REPLACE INTO voice_embeddings (segment_id, embedding) VALUES (?1, ?2)",
            params![segment_id, bytes],
        )?;
        Ok(())
    }

    pub fn voice_lines(&self, meeting_id: i64) -> Result<Vec<VoiceLine>, StoreError> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT s.id, s.speaker, s.voice_group, v.embedding
             FROM transcript_segments s JOIN voice_embeddings v ON v.segment_id = s.id
             WHERE s.meeting_id = ?1 AND s.source = 'them'
             ORDER BY s.start_ms, s.id",
        )?;
        let lines = stmt
            .query_map([meeting_id], |row| {
                let bytes: Vec<u8> = row.get(3)?;
                Ok(VoiceLine {
                    segment_id: row.get(0)?,
                    speaker: row.get(1)?,
                    voice_group: row.get(2)?,
                    embedding: bytes
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|four| f32::from_le_bytes(*four))
                        .collect(),
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(lines)
    }

    pub fn has_call_names(&self, meeting_id: i64) -> Result<bool, StoreError> {
        Ok(self.conn().query_row(
            "SELECT EXISTS (SELECT 1 FROM transcript_segments
             WHERE meeting_id = ?1 AND source = 'them'
               AND speaker IS NOT NULL AND voice_group IS NULL)",
            [meeting_id],
            |row| row.get(0),
        )?)
    }

    pub fn apply_voice_labels(
        &self,
        meeting_id: i64,
        labels: &[VoiceLabel],
    ) -> Result<Vec<i64>, StoreError> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let mut changed = Vec::new();
        {
            let mut update = tx.prepare(
                "UPDATE transcript_segments SET voice_group = ?1, speaker = ?2
                 WHERE id = ?3 AND meeting_id = ?4 AND source = 'them'
                   AND (voice_group IS NOT NULL OR speaker IS NULL)
                   AND (voice_group IS NOT ?1 OR speaker IS NOT ?2)",
            )?;
            for label in labels {
                if update.execute(params![
                    label.group,
                    label.label,
                    label.segment_id,
                    meeting_id
                ])? > 0
                {
                    changed.push(label.segment_id);
                }
            }
        }
        tx.commit()?;
        Ok(changed)
    }

    pub fn rename_speaker(
        &self,
        meeting_id: i64,
        from: &str,
        to: &str,
    ) -> Result<Vec<i64>, StoreError> {
        let conn = self.conn();
        let mut rename = conn.prepare(
            "UPDATE transcript_segments SET speaker = ?3, voice_group = NULL
             WHERE meeting_id = ?1 AND source = 'them' AND speaker = ?2
             RETURNING id",
        )?;
        let ids = rename
            .query_map(params![meeting_id, from, to], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        Ok(ids)
    }

    pub fn set_voice_groups_error(
        &self,
        meeting_id: i64,
        error: Option<&str>,
    ) -> Result<(), StoreError> {
        let changed = self.conn().execute(
            "UPDATE meetings SET voice_groups_error = ?1 WHERE id = ?2",
            params![error, meeting_id],
        )?;
        if changed == 0 {
            return Err(StoreError::MeetingNotFound(meeting_id));
        }
        Ok(())
    }

    pub fn delete_all_voice_embeddings(&self) -> Result<usize, StoreError> {
        Ok(self.conn().execute("DELETE FROM voice_embeddings", [])?)
    }

    pub fn names_without_voice_embeddings(
        &self,
        meeting_id: i64,
    ) -> Result<HashSet<String>, StoreError> {
        let conn = self.conn();
        let mut names = conn.prepare(
            "SELECT DISTINCT speaker FROM transcript_segments
             WHERE meeting_id = ?1 AND source = 'them' AND speaker IS NOT NULL
               AND id NOT IN (SELECT segment_id FROM voice_embeddings)",
        )?;
        let names = names
            .query_map([meeting_id], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        Ok(names)
    }

    pub fn delete_voice_embeddings_of_meetings(
        &self,
        started_before_ms: i64,
        ended_by_ms: i64,
    ) -> Result<usize, StoreError> {
        Ok(self.conn().execute(
            "DELETE FROM voice_embeddings WHERE segment_id IN (
                 SELECT s.id FROM transcript_segments s JOIN meetings m ON m.id = s.meeting_id
                 WHERE m.started_at < ?1 AND m.ended_at <= ?2)",
            [started_before_ms, ended_by_ms],
        )?)
    }
}

#[cfg(test)]
mod testing;
#[cfg(test)]
mod tests;
