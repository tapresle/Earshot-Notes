use std::fs::File;
use std::io::{self, Read, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::MutexGuard;
use std::time::Duration;

use self::watch::{Step, Watch};
use super::usable::{self, UnusableModel};
use super::{
    KnownModel, file_place, found_file, read_in_parts, sha256_in_parts, unfinished_copies,
};
use crate::store::{ModelRecord, ModelSource, Store, StoreError};

pub mod watch;

const TURN_POLL: Duration = Duration::from_millis(200);

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("the import was cancelled")]
    Cancelled,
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
    watch: &Watch,
) -> Result<ModelRecord, ImportError> {
    if !has_gguf_header(source)? {
        return Err(ImportError::NotAModel);
    }
    let sha256 = checksum_of_usable_model(source, known, watch)?;
    let _importing = wait_for_a_turn(watch)?;
    watch.stop_if_cancelled()?;
    if let Some(known) = known.iter().find(|k| k.sha256 == sha256)
        && found_file::needs_check(known, store, models_dir)?
        && has_the_contents_of(known, models_dir, watch)?
        && let Some(found) = found_file::list(known, store, models_dir)?
    {
        return Ok(found);
    }
    if let Some(existing) = store.model_by_sha256(&sha256)? {
        return Ok(existing);
    }
    copy_and_save(source, sha256, models_dir, store, known, watch)
}

fn wait_for_a_turn(watch: &Watch) -> Result<MutexGuard<'static, ()>, ImportError> {
    if let Some(turn) = file_place::try_import_alone() {
        return Ok(turn);
    }
    watch.report(Step::Waiting);
    loop {
        watch.stop_if_cancelled()?;
        std::thread::sleep(TURN_POLL);
        if let Some(turn) = file_place::try_import_alone() {
            return Ok(turn);
        }
    }
}

fn checksum(path: &Path, watch: &Watch) -> Result<String, ImportError> {
    let total = std::fs::metadata(path)?.len();
    let checking = |done, total| Step::Checking { done, total };
    sha256_in_parts(path, watch.after_each_part(total, checking))
}

fn has_the_contents_of(
    known: &KnownModel,
    models_dir: &Path,
    watch: &Watch,
) -> Result<bool, ImportError> {
    let sha256 = match checksum(&models_dir.join(known.file_name), watch) {
        Err(ImportError::Io(error)) => Err(error),
        sha256 => Ok(sha256?),
    };
    Ok(found_file::has_the_contents_of(known, sha256))
}

fn checksum_of_usable_model(
    source: &Path,
    known: &[KnownModel],
    watch: &Watch,
) -> Result<String, ImportError> {
    let Err(unusable) = usable::measured_context_limit(source) else {
        return checksum(source, watch);
    };
    if !has_the_size_of_a_known_model(source, known)? {
        return Err(unusable.into());
    }
    let sha256 = checksum(source, watch)?;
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
    watch: &Watch,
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
    let saved = copy(source, &copying, watch).and_then(|()| {
        let _saving = file_place::save_alone();
        let dest = file_place::for_import(&id, &file_name, models_dir, store)?;
        save_import(&copying, &dest, &record_at(&dest), store)
    });
    if saved.is_err() {
        let _ = std::fs::remove_file(&copying);
    }
    saved
}

fn copy(source: &Path, copying: &Path, watch: &Watch) -> Result<(), ImportError> {
    let total = std::fs::metadata(source)?.len();
    if !on_one_disk(source, copying.parent().unwrap_or(copying))? {
        return copy_between_disks(source, copying, total, watch);
    }
    watch.report(Step::Copying { done: 0, total });
    std::fs::copy(source, copying)?;
    watch.stop_if_cancelled()
}

fn on_one_disk(a: &Path, b: &Path) -> io::Result<bool> {
    Ok(std::fs::metadata(a)?.dev() == std::fs::metadata(b)?.dev())
}

fn copy_between_disks(
    source: &Path,
    copying: &Path,
    total: u64,
    watch: &Watch,
) -> Result<(), ImportError> {
    let mut after_each_part =
        watch.after_each_part(total, |done, total| Step::Copying { done, total });
    let mut copy = File::create(copying)?;
    read_in_parts(source, |part| {
        copy.write_all(part)?;
        after_each_part(part.len())
    })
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
