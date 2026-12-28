mod memory;
mod reader;
mod shape;

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

pub use memory::{
    MIN_UNKNOWN_CONTEXT, UNKNOWN_MODEL_MEMORY_BUDGET_BYTES, UNKNOWN_MODEL_RUNTIME_RESERVE_BYTES,
    kv_bytes_per_token, unknown_context_limit,
};
use reader::{Reader, skip_value};
use shape::{Entry, shape_from_entries};

const MAX_HEADER_BYTES: usize = 64 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum GgufError {
    #[error("couldn't read the model header: {0}")]
    Io(#[from] io::Error),
    #[error("the file isn't a GGUF model")]
    NotAGguf,
    #[error("the GGUF header is truncated or needs more than 64 MiB")]
    Truncated,
    #[error("GGUF version {0} is too old to read")]
    OldVersion(u32),
    #[error("the GGUF header has an unknown value type {0}")]
    UnknownValueType(u32),
    #[error("the GGUF header has no {0}")]
    Missing(String),
    #[error("the GGUF header has a malformed {0}: {1}")]
    Malformed(String, String),
    #[error(
        "the model file is {file_size} bytes, at or over the {budget} byte memory budget for unlisted models"
    )]
    OverBudget { file_size: u64, budget: u64 },
    #[error("the memory budget allows only {limit} tokens, below the minimum of {minimum}")]
    TooLittleMemory { limit: usize, minimum: usize },
    #[error("the model reads only {limit} tokens, below the minimum of {minimum}")]
    ShortContext { limit: usize, minimum: usize },
}

#[derive(Debug, Clone, PartialEq)]
pub struct AttentionShape {
    pub architecture: String,
    pub block_count: u64,
    pub head_count: u64,
    pub head_count_kv: HeadCountKv,
    pub embedding_length: u64,
    pub key_length: Option<u64>,
    pub value_length: Option<u64>,
    pub context_length: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum HeadCountKv {
    Scalar(u64),
    PerLayer(Vec<u64>),
}

pub fn read_header(path: &Path) -> Result<AttentionShape, GgufError> {
    let file = File::open(path)?;
    let mut bytes = Vec::new();
    file.take(MAX_HEADER_BYTES as u64).read_to_end(&mut bytes)?;
    parse(&bytes)
}

fn parse(bytes: &[u8]) -> Result<AttentionShape, GgufError> {
    let mut reader = Reader { bytes, offset: 0 };
    if reader.take(4)? != b"GGUF" {
        return Err(GgufError::NotAGguf);
    }
    let version = reader.u32()?;
    if version < 2 {
        return Err(GgufError::OldVersion(version));
    }
    let _tensor_count = reader.u64()?;
    let metadata_count = reader.u64()?;
    let mut entries: Vec<Entry> = Vec::new();
    for _ in 0..metadata_count {
        let key = reader.string()?;
        let value_type = reader.u32()?;
        if !key.starts_with("tokenizer.") {
            entries.push(Entry {
                key,
                value_type,
                offset: reader.offset,
            });
        }
        skip_value(&mut reader, value_type, 0)?;
    }
    shape_from_entries(bytes, &entries)
}

#[cfg(test)]
pub(crate) mod testing;

#[cfg(test)]
mod tests;
