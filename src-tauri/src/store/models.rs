use std::path::Path;

use rusqlite::{OptionalExtension, Row, params};
use serde::Serialize;

use super::{Store, StoreError, now_ms};

const SELECTED_MODEL: &str = "selected_model_id";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ModelSource {
    Import,
    Download,
}

impl ModelSource {
    fn as_str(self) -> &'static str {
        match self {
            ModelSource::Import => "import",
            ModelSource::Download => "download",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelRecord {
    pub id: String,
    pub display_name: String,
    pub file_path: String,
    pub size_bytes: i64,
    pub sha256: String,
    pub source: ModelSource,
    pub source_url: Option<String>,
    pub version: Option<String>,
    pub min_runtime: Option<String>,
    pub added_at: i64,
}

const COLUMNS: &str = "id, display_name, file_path, size_bytes, sha256, source, source_url, version, min_runtime, added_at";

fn from_row(row: &Row) -> rusqlite::Result<ModelRecord> {
    let source: String = row.get(5)?;
    Ok(ModelRecord {
        id: row.get(0)?,
        display_name: row.get(1)?,
        file_path: row.get(2)?,
        size_bytes: row.get(3)?,
        sha256: row.get(4)?,
        source: if source == "download" {
            ModelSource::Download
        } else {
            ModelSource::Import
        },
        source_url: row.get(6)?,
        version: row.get(7)?,
        min_runtime: row.get(8)?,
        added_at: row.get(9)?,
    })
}

impl Store {
    pub fn save_model(&self, model: &ModelRecord) -> Result<ModelRecord, StoreError> {
        let added_at = now_ms();
        self.conn().execute(
            &format!(
                "INSERT INTO models ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                 ON CONFLICT (id) DO UPDATE SET
                     display_name = excluded.display_name,
                     file_path = excluded.file_path,
                     size_bytes = excluded.size_bytes,
                     sha256 = excluded.sha256,
                     source = excluded.source,
                     source_url = excluded.source_url,
                     version = excluded.version,
                     min_runtime = excluded.min_runtime,
                     added_at = excluded.added_at"
            ),
            params![
                model.id,
                model.display_name,
                model.file_path,
                model.size_bytes,
                model.sha256,
                model.source.as_str(),
                model.source_url,
                model.version,
                model.min_runtime,
                added_at,
            ],
        )?;
        Ok(ModelRecord {
            added_at,
            ..model.clone()
        })
    }

    pub fn save_model_keeping_selection(
        &self,
        model: &ModelRecord,
    ) -> Result<ModelRecord, StoreError> {
        let in_use = self.selected_model()?;
        let saved = self.save_model(model)?;
        self.select_model(in_use.as_ref().map_or(&saved.id, |m| &m.id))?;
        Ok(saved)
    }

    pub fn model_by_sha256(&self, sha256: &str) -> Result<Option<ModelRecord>, StoreError> {
        Ok(self
            .conn()
            .query_row(
                &format!("SELECT {COLUMNS} FROM models WHERE sha256 = ?1"),
                [sha256],
                from_row,
            )
            .optional()?)
    }

    pub fn model_by_id(&self, id: &str) -> Result<Option<ModelRecord>, StoreError> {
        Ok(self
            .conn()
            .query_row(
                &format!("SELECT {COLUMNS} FROM models WHERE id = ?1"),
                [id],
                from_row,
            )
            .optional()?)
    }

    pub fn set_model_path(&self, id: &str, path: &Path) -> Result<(), StoreError> {
        self.conn().execute(
            "UPDATE models SET file_path = ?1 WHERE id = ?2",
            params![path.to_string_lossy(), id],
        )?;
        Ok(())
    }

    pub fn delete_model(&self, id: &str) -> Result<(), StoreError> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        if tx.execute("DELETE FROM models WHERE id = ?1", [id])? == 0 {
            return Err(StoreError::ModelNotFound(id.to_owned()));
        }
        tx.execute(
            "DELETE FROM settings WHERE key = ?1 AND value = ?2",
            params![SELECTED_MODEL, id],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn list_models(&self) -> Result<Vec<ModelRecord>, StoreError> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!(
            "SELECT {COLUMNS} FROM models ORDER BY added_at DESC, id"
        ))?;
        let models = stmt.query_map([], from_row)?.collect::<Result<_, _>>()?;
        Ok(models)
    }

    pub fn select_model(&self, id: &str) -> Result<(), StoreError> {
        let conn = self.conn();
        let exists: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM models WHERE id = ?1)",
            [id],
            |row| row.get(0),
        )?;
        if !exists {
            return Err(StoreError::ModelNotFound(id.to_owned()));
        }
        conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![SELECTED_MODEL, id],
        )?;
        Ok(())
    }

    pub fn selected_model(&self) -> Result<Option<ModelRecord>, StoreError> {
        Ok(self
            .conn()
            .query_row(
                &format!(
                    "SELECT {COLUMNS} FROM models
                     ORDER BY id = (SELECT value FROM settings WHERE key = ?1) DESC, added_at DESC
                     LIMIT 1"
                ),
                [SELECTED_MODEL],
                from_row,
            )
            .optional()?)
    }
}

#[cfg(test)]
mod tests;
