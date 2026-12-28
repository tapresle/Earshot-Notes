use std::path::{Path, PathBuf};

use super::gguf::testing::{ShapeSpec, header_bytes};
use super::{KnownModel, QWEN_3_5_4B, sha256_file};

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
