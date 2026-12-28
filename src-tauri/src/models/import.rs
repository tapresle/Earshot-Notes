use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use super::usable::{self, UnusableModel};
use super::{KnownModel, file_place, found_file, sha256_file, unfinished_copies};
use crate::store::{ModelRecord, ModelSource, Store, StoreError};

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("that file isn't a GGUF model")]
    NotAModel,
    #[error(transparent)]
    Unusable(#[from] UnusableModel),
    #[error("couldn't read or copy the model: {0}")]
    Io(#[from] io::Error),
    #[error(transparent)]
    Store(#[from] StoreError),
}

pub fn import(
    source: &Path,
    models_dir: &Path,
    store: &Store,
    known: &[KnownModel],
) -> Result<ModelRecord, ImportError> {
    if !has_gguf_header(source)? {
        return Err(ImportError::NotAModel);
    }
    let sha256 = checksum_of_usable_model(source, known)?;
    let _importing = file_place::import_alone();
    if let Some(known) = known.iter().find(|k| k.sha256 == sha256)
        && found_file::needs_check(known, store, models_dir)?
        && let Some(found) = found_file::check(known, store, models_dir)?
    {
        return Ok(found);
    }
    if let Some(existing) = store.model_by_sha256(&sha256)? {
        return Ok(existing);
    }
    copy_and_save(source, sha256, models_dir, store, known)
}

fn checksum_of_usable_model(source: &Path, known: &[KnownModel]) -> Result<String, ImportError> {
    let Err(unusable) = usable::measured_context_limit(source) else {
        return Ok(sha256_file(source)?);
    };
    if !has_the_size_of_a_known_model(source, known)? {
        return Err(unusable.into());
    }
    let sha256 = sha256_file(source)?;
    if known.iter().any(|k| k.sha256 == sha256) {
        Ok(sha256)
    } else {
        Err(unusable.into())
    }
}

fn has_the_size_of_a_known_model(source: &Path, known: &[KnownModel]) -> io::Result<bool> {
    let size = std::fs::metadata(source)?.len();
    Ok(known.iter().any(|k| k.size_bytes == size))
}

fn copy_and_save(
    source: &Path,
    sha256: String,
    models_dir: &Path,
    store: &Store,
    known: &[KnownModel],
) -> Result<ModelRecord, ImportError> {
    let known = known.iter().find(|k| k.sha256 == sha256);
    let id = known.map_or_else(|| local_id(&sha256), |k| k.id.to_owned());
    let file_name = match known {
        Some(k) => k.file_name.to_owned(),
        None => source
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "model.gguf".into()),
    };
    std::fs::create_dir_all(models_dir)?;
    let copying = copying_path(&id, models_dir);
    let size_bytes = std::fs::metadata(source)?.len();
    let record_at = |dest: &Path| ModelRecord {
        id: id.clone(),
        display_name: known.map_or_else(
            || {
                source
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "Imported model".into())
            },
            |k| k.display_name.to_owned(),
        ),
        file_path: dest.to_string_lossy().into_owned(),
        size_bytes: size_bytes as i64,
        sha256: sha256.clone(),
        source: ModelSource::Import,
        source_url: known.map(KnownModel::url),
        version: known.map(|k| k.version.to_owned()),
        min_runtime: known.map(|k| k.min_runtime.to_owned()),
        added_at: 0,
    };
    let saved = std::fs::copy(source, &copying)
        .map_err(ImportError::from)
        .and_then(|_| {
            let _saving = file_place::save_alone();
            let dest = file_place::for_import(&id, &file_name, models_dir, store)?;
            save_import(&copying, &dest, &record_at(&dest), store)
        });
    if saved.is_err() {
        let _ = std::fs::remove_file(&copying);
    }
    saved
}

fn save_import(
    copying: &Path,
    dest: &Path,
    record: &ModelRecord,
    store: &Store,
) -> Result<ModelRecord, ImportError> {
    let is_new = !dest.exists();
    std::fs::rename(copying, dest)?;
    let saved = store.save_model_keeping_selection(record);
    if saved.is_err() && is_new {
        let _ = std::fs::remove_file(dest);
    }
    Ok(saved?)
}

fn local_id(sha256: &str) -> String {
    format!("local-{}", &sha256[..12])
}

fn copying_path(id: &str, models_dir: &Path) -> PathBuf {
    models_dir.join(unfinished_copies::name(id))
}

fn has_gguf_header(path: &Path) -> io::Result<bool> {
    let mut magic = [0u8; 4];
    match File::open(path)?.read_exact(&mut magic) {
        Ok(()) => Ok(&magic == b"GGUF"),
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(false),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests;
