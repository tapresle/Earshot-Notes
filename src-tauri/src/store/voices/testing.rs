use crate::store::Store;

impl Store {
    pub(crate) fn voice_embedding_count(&self) -> i64 {
        self.conn()
            .query_row("SELECT COUNT(*) FROM voice_embeddings", [], |row| {
                row.get(0)
            })
            .unwrap()
    }

    pub(crate) fn set_meeting_times(&self, meeting_id: i64, started_at: i64, ended_at: i64) {
        self.conn()
            .execute(
                "UPDATE meetings SET started_at = ?2, ended_at = ?3 WHERE id = ?1",
                [meeting_id, started_at, ended_at],
            )
            .unwrap();
    }

    pub(crate) fn hide_voice_embeddings(&self) {
        self.conn()
            .execute_batch("ALTER TABLE voice_embeddings RENAME TO hidden_voice_embeddings")
            .unwrap();
    }

    pub(crate) fn show_voice_embeddings(&self) {
        self.conn()
            .execute_batch("ALTER TABLE hidden_voice_embeddings RENAME TO voice_embeddings")
            .unwrap();
    }
}
