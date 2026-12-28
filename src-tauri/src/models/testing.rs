use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use super::gguf::testing::{ShapeSpec, header_bytes};
use super::import::watch::Watch;
use super::import::{self, ImportError};
use super::{KnownModel, QWEN_3_5_4B, sha256_file};
use crate::store::{ModelRecord, Store};

pub(super) fn fake_gguf(dir: &Path, name: &str, body: &[u8]) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, gguf_contents(body)).unwrap();
    path
}

pub(super) fn gguf_contents(body: &[u8]) -> Vec<u8> {
    [header_bytes(&ShapeSpec::base()), body.to_vec()].concat()
}

pub(super) fn known_file(source: &Path) -> KnownModel {
    KnownModel {
        sha256: Box::leak(sha256_file(source).unwrap().into_boxed_str()),
        ..QWEN_3_5_4B
    }
}

pub(super) fn import(
    source: &Path,
    models_dir: &Path,
    store: &Store,
    known: &[KnownModel],
) -> Result<ModelRecord, ImportError> {
    let cancelled = AtomicBool::new(false);
    let watch = Watch::new(&cancelled, &|_| {});
    import::import(source, models_dir, store, known, &watch)
}
