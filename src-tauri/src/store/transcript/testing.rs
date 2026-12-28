use super::*;

impl Store {
    pub(crate) fn move_recording_start_back(&self, meeting_id: i64, ms: i64) {
        self.conn()
            .execute(
                "UPDATE meetings SET started_at = started_at - ?1 WHERE id = ?2",
                params![ms, meeting_id],
            )
            .unwrap();
    }
}
