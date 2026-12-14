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

    #[cfg(test)]
    pub fn voice_embedding_count(&self) -> i64 {
        self.conn()
            .query_row("SELECT COUNT(*) FROM voice_embeddings", [], |row| {
                row.get(0)
            })
            .unwrap()
    }

    pub fn delete_all_voice_embeddings(&self) -> Result<usize, StoreError> {
        Ok(self.conn().execute("DELETE FROM voice_embeddings", [])?)
    }

    pub fn delete_voice_embeddings_started_before(
        &self,
        cutoff_ms: i64,
    ) -> Result<usize, StoreError> {
        Ok(self.conn().execute(
            "DELETE FROM voice_embeddings WHERE segment_id IN (
                 SELECT s.id FROM transcript_segments s JOIN meetings m ON m.id = s.meeting_id
                 WHERE m.started_at < ?1 AND m.ended_at IS NOT NULL)",
            [cutoff_ms],
        )?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{NewSegment, Source};

    fn segment(
        store: &Store,
        meeting_id: i64,
        source: Source,
        start_ms: i64,
        speaker: Option<&str>,
    ) -> i64 {
        store
            .insert_segment(NewSegment {
                meeting_id,
                source,
                start_ms,
                end_ms: start_ms + 1_000,
                text: "Hello there.".into(),
                language: None,
                speaker: speaker.map(str::to_owned),
            })
            .unwrap()
            .id
    }

    fn label(segment_id: i64, group: i64, label: &str) -> VoiceLabel {
        VoiceLabel {
            segment_id,
            group,
            label: label.into(),
        }
    }

    fn speakers(store: &Store, meeting_id: i64) -> Vec<Option<String>> {
        store
            .list_segments(meeting_id)
            .unwrap()
            .into_iter()
            .map(|s| s.speaker)
            .collect()
    }

    #[test]
    fn keeps_each_embedding_exactly() {
        let store = Store::open_in_memory().unwrap();
        let meeting = store.create_meeting("Sync").unwrap();
        let id = segment(&store, meeting.id, Source::Them, 0, None);
        store.save_voice_embedding(id, &[0.25, -1.5, 3.0]).unwrap();
        let lines = store.voice_lines(meeting.id).unwrap();
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].embedding, vec![0.25, -1.5, 3.0]);
    }

    #[test]
    fn lists_only_participant_lines_with_embeddings_in_time_order() {
        let store = Store::open_in_memory().unwrap();
        let meeting = store.create_meeting("Sync").unwrap();
        let later = segment(&store, meeting.id, Source::Them, 5_000, None);
        let earlier = segment(&store, meeting.id, Source::Them, 1_000, Some("Ava Stone"));
        let mine = segment(&store, meeting.id, Source::Me, 0, None);
        segment(&store, meeting.id, Source::Them, 9_000, None);
        for id in [later, earlier, mine] {
            store.save_voice_embedding(id, &[1.0]).unwrap();
        }
        let ids: Vec<i64> = store
            .voice_lines(meeting.id)
            .unwrap()
            .iter()
            .map(|l| l.segment_id)
            .collect();
        assert_eq!(ids, vec![earlier, later]);
    }

    #[test]
    fn never_relabels_a_line_a_call_app_named() {
        let store = Store::open_in_memory().unwrap();
        let meeting = store.create_meeting("Sync").unwrap();
        let named = segment(&store, meeting.id, Source::Them, 0, Some("Ava Stone"));
        let unnamed = segment(&store, meeting.id, Source::Them, 2_000, None);
        let changed = store
            .apply_voice_labels(
                meeting.id,
                &[label(named, 0, "Speaker 1"), label(unnamed, 0, "Ava Stone")],
            )
            .unwrap();
        assert_eq!(changed, vec![unnamed]);
        assert_eq!(
            speakers(&store, meeting.id),
            vec![Some("Ava Stone".into()), Some("Ava Stone".into())]
        );
    }

    #[test]
    fn relabels_its_own_lines_and_reports_only_changes() {
        let store = Store::open_in_memory().unwrap();
        let meeting = store.create_meeting("Sync").unwrap();
        let line = segment(&store, meeting.id, Source::Them, 0, None);
        let first = store.apply_voice_labels(meeting.id, &[label(line, 0, "Speaker 1")]);
        assert_eq!(first.unwrap(), vec![line]);
        let same = store.apply_voice_labels(meeting.id, &[label(line, 0, "Speaker 1")]);
        assert!(same.unwrap().is_empty());
        let moved = store.apply_voice_labels(meeting.id, &[label(line, 1, "Speaker 2")]);
        assert_eq!(moved.unwrap(), vec![line]);
        assert_eq!(speakers(&store, meeting.id), vec![Some("Speaker 2".into())]);
    }

    #[test]
    fn never_labels_a_line_of_another_meeting_or_the_note_taker() {
        let store = Store::open_in_memory().unwrap();
        let meeting = store.create_meeting("Sync").unwrap();
        let other = store.create_meeting("Other").unwrap();
        let elsewhere = segment(&store, other.id, Source::Them, 0, None);
        let mine = segment(&store, meeting.id, Source::Me, 0, None);
        let changed = store
            .apply_voice_labels(
                meeting.id,
                &[
                    label(elsewhere, 0, "Speaker 1"),
                    label(mine, 0, "Speaker 1"),
                ],
            )
            .unwrap();
        assert!(changed.is_empty());
    }

    #[test]
    fn counts_only_names_from_a_call_app() {
        let store = Store::open_in_memory().unwrap();
        let meeting = store.create_meeting("Sync").unwrap();
        let line = segment(&store, meeting.id, Source::Them, 0, None);
        assert!(!store.has_call_names(meeting.id).unwrap());
        store
            .apply_voice_labels(meeting.id, &[label(line, 0, "Speaker 1")])
            .unwrap();
        assert!(!store.has_call_names(meeting.id).unwrap());
        segment(&store, meeting.id, Source::Them, 2_000, Some("Ava Stone"));
        assert!(store.has_call_names(meeting.id).unwrap());
    }

    #[test]
    fn deletes_embeddings_of_finished_meetings_that_started_before_the_cutoff() {
        let store = Store::open_in_memory().unwrap();
        let old = store.create_meeting("Old").unwrap();
        let recording = store.create_meeting("Still recording").unwrap();
        let recent = store.create_meeting("Recent").unwrap();
        let mut ids = Vec::new();
        for meeting in [&old, &recording, &recent] {
            store.begin_recording(meeting.id).unwrap();
            let id = segment(&store, meeting.id, Source::Them, 0, None);
            store.save_voice_embedding(id, &[1.0]).unwrap();
            ids.push(id);
        }
        store.end_recording(old.id).unwrap();
        store.end_recording(recent.id).unwrap();
        store
            .conn()
            .execute(
                "UPDATE meetings SET started_at = 1000 WHERE id IN (?1, ?2)",
                params![old.id, recording.id],
            )
            .unwrap();
        assert_eq!(
            store.delete_voice_embeddings_started_before(2_000).unwrap(),
            1
        );
        assert!(store.voice_lines(old.id).unwrap().is_empty());
        assert_eq!(store.voice_lines(recording.id).unwrap().len(), 1);
        assert_eq!(store.voice_lines(recent.id).unwrap().len(), 1);
    }

    #[test]
    fn deleting_a_meeting_deletes_its_embeddings() {
        let store = Store::open_in_memory().unwrap();
        let meeting = store.create_meeting("Sync").unwrap();
        let id = segment(&store, meeting.id, Source::Them, 0, None);
        store.save_voice_embedding(id, &[1.0]).unwrap();
        store.delete_meeting(meeting.id).unwrap();
        let rows: i64 = store
            .conn()
            .query_row("SELECT COUNT(*) FROM voice_embeddings", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(rows, 0);
    }

    #[test]
    fn deletes_every_embedding() {
        let store = Store::open_in_memory().unwrap();
        for title in ["One", "Two"] {
            let meeting = store.create_meeting(title).unwrap();
            let id = segment(&store, meeting.id, Source::Them, 0, None);
            store.save_voice_embedding(id, &[1.0]).unwrap();
        }
        assert_eq!(store.delete_all_voice_embeddings().unwrap(), 2);
    }

    #[test]
    fn stores_and_clears_the_grouping_error() {
        let store = Store::open_in_memory().unwrap();
        let meeting = store.create_meeting("Sync").unwrap();
        store
            .set_voice_groups_error(meeting.id, Some("the voice model isn't downloaded"))
            .unwrap();
        assert_eq!(
            store
                .get_meeting(meeting.id)
                .unwrap()
                .voice_groups_error
                .as_deref(),
            Some("the voice model isn't downloaded")
        );
        store.set_voice_groups_error(meeting.id, None).unwrap();
        assert_eq!(
            store.get_meeting(meeting.id).unwrap().voice_groups_error,
            None
        );
        assert!(matches!(
            store.set_voice_groups_error(9_999, None),
            Err(StoreError::MeetingNotFound(9_999))
        ));
    }

    #[test]
    fn renames_every_participant_line_with_the_name_in_one_meeting() {
        let store = Store::open_in_memory().unwrap();
        let meeting = store.create_meeting("Sync").unwrap();
        let other = store.create_meeting("Retro").unwrap();
        let grouped = segment(&store, meeting.id, Source::Them, 0, None);
        let named = segment(&store, meeting.id, Source::Them, 1_000, Some("Speaker 2"));
        let mine = segment(&store, meeting.id, Source::Me, 2_000, Some("Speaker 2"));
        let elsewhere = segment(&store, other.id, Source::Them, 0, Some("Speaker 2"));
        let kept = segment(&store, meeting.id, Source::Them, 3_000, Some("Speaker 1"));
        store
            .apply_voice_labels(meeting.id, &[label(grouped, 1, "Speaker 2")])
            .unwrap();

        let mut renamed = store
            .rename_speaker(meeting.id, "Speaker 2", "Cy Park")
            .unwrap();
        renamed.sort();

        assert_eq!(renamed, vec![grouped, named]);
        let speakers: Vec<(i64, Option<String>)> = store
            .list_segments(meeting.id)
            .unwrap()
            .into_iter()
            .map(|s| (s.id, s.speaker))
            .collect();
        assert_eq!(
            speakers,
            vec![
                (grouped, Some("Cy Park".into())),
                (named, Some("Cy Park".into())),
                (mine, Some("Speaker 2".into())),
                (kept, Some("Speaker 1".into()))
            ]
        );
        assert_eq!(
            store.list_segments(other.id).unwrap()[0].speaker.as_deref(),
            Some("Speaker 2")
        );
        assert_eq!(elsewhere, store.list_segments(other.id).unwrap()[0].id);
    }

    #[test]
    fn a_renamed_line_is_never_relabeled_by_the_job() {
        let store = Store::open_in_memory().unwrap();
        let meeting = store.create_meeting("Sync").unwrap();
        let line = segment(&store, meeting.id, Source::Them, 0, None);
        store
            .apply_voice_labels(meeting.id, &[label(line, 0, "Speaker 1")])
            .unwrap();
        store
            .rename_speaker(meeting.id, "Speaker 1", "Cy Park")
            .unwrap();

        let changed = store
            .apply_voice_labels(meeting.id, &[label(line, 3, "Speaker 4")])
            .unwrap();

        assert!(changed.is_empty());
        assert_eq!(
            store.list_segments(meeting.id).unwrap()[0]
                .speaker
                .as_deref(),
            Some("Cy Park")
        );
    }
}
