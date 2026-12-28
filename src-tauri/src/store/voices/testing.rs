use crate::store::Store;

impl Store {
    pub(crate) fn voice_embedding_count(&self) -> i64 {
        self.conn()
            .query_row("SELECT COUNT(*) FROM voice_embeddings", [], |row| {
                row.get(0)
            })
            .unwrap()
    }
}
