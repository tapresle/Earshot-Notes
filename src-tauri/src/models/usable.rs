use std::io;
use std::path::Path;

use super::gguf::{self, GgufError};
use crate::llm::llama::MAX_CONTEXT;

#[derive(Debug, thiserror::Error)]
pub enum UnusableModel {
    #[error(
        "this model is too large for Earshot Notes. The file is {} GB, and the file and its \
         working memory must fit in {} GB",
        gigabytes(*.file_size),
        gigabytes(gguf::UNKNOWN_MODEL_MEMORY_BUDGET_BYTES)
    )]
    TooLarge { file_size: u64 },
    #[error("this model can read too little text at once to summarize a meeting")]
    ShortContext,
    #[error(
        "Earshot Notes can't read this model file. It may be damaged or a kind that isn't supported"
    )]
    Unreadable,
    #[error("couldn't open the model file: {0}")]
    Io(#[from] io::Error),
}

pub fn measured_context_limit(path: &Path) -> Result<usize, UnusableModel> {
    let file_size = std::fs::metadata(path)?.len();
    gguf::read_header(path)
        .and_then(|shape| {
            gguf::unknown_context_limit(
                &shape,
                file_size,
                gguf::UNKNOWN_MODEL_MEMORY_BUDGET_BYTES,
                MAX_CONTEXT,
            )
        })
        .map_err(|error| {
            log::warn!("a model file can't be used: {error}");
            unusable(error, file_size)
        })
}

fn unusable(error: GgufError, file_size: u64) -> UnusableModel {
    match error {
        GgufError::OverBudget { .. } | GgufError::TooLittleMemory { .. } => {
            UnusableModel::TooLarge { file_size }
        }
        GgufError::ShortContext { .. } => UnusableModel::ShortContext,
        GgufError::Io(error) => UnusableModel::Io(error),
        GgufError::NotAGguf
        | GgufError::Truncated
        | GgufError::OldVersion(_)
        | GgufError::UnknownValueType(_)
        | GgufError::Missing(_)
        | GgufError::Malformed(..) => UnusableModel::Unreadable,
    }
}

fn gigabytes(bytes: u64) -> String {
    format!("{:.1}", bytes as f64 / 1e9)
}

#[cfg(test)]
mod tests;
