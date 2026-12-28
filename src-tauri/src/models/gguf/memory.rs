use super::{AttentionShape, GgufError, HeadCountKv};

pub const UNKNOWN_MODEL_MEMORY_BUDGET_BYTES: u64 = 10 * 1024 * 1024 * 1024;
pub const UNKNOWN_MODEL_RUNTIME_RESERVE_BYTES: u64 = 512 * 1024 * 1024;
pub const MIN_UNKNOWN_CONTEXT: usize = 4096;
const CONTEXT_ALIGNMENT: usize = 256;

pub fn kv_bytes_per_token(shape: &AttentionShape) -> Result<u128, GgufError> {
    let head_length = shape.embedding_length.div_ceil(shape.head_count);
    let key_length = u128::from(shape.key_length.unwrap_or(head_length));
    let value_length = u128::from(shape.value_length.unwrap_or(head_length));
    let layer_bytes = |heads: u64| -> Result<u128, GgufError> {
        u128::from(heads)
            .checked_mul(key_length + value_length)
            .and_then(|bytes| bytes.checked_mul(2))
            .ok_or_else(|| {
                GgufError::Malformed(
                    "attention shape".to_owned(),
                    "the key-value cache size overflows".to_owned(),
                )
            })
    };
    match &shape.head_count_kv {
        HeadCountKv::Scalar(heads) => layer_bytes(*heads).and_then(|per_layer| {
            per_layer
                .checked_mul(u128::from(shape.block_count))
                .ok_or_else(|| {
                    GgufError::Malformed(
                        "attention shape".to_owned(),
                        "the key-value cache size overflows".to_owned(),
                    )
                })
        }),
        HeadCountKv::PerLayer(heads) => heads.iter().try_fold(0u128, |total, &layer_heads| {
            layer_bytes(layer_heads).and_then(|per_layer| {
                total.checked_add(per_layer).ok_or_else(|| {
                    GgufError::Malformed(
                        "attention shape".to_owned(),
                        "the key-value cache size overflows".to_owned(),
                    )
                })
            })
        }),
    }
}

pub fn unknown_context_limit(
    shape: &AttentionShape,
    file_size_bytes: u64,
    budget_bytes: u64,
    max_context: usize,
) -> Result<usize, GgufError> {
    if file_size_bytes >= budget_bytes {
        return Err(GgufError::OverBudget {
            file_size: file_size_bytes,
            budget: budget_bytes,
        });
    }
    let native = usize::try_from(shape.context_length).unwrap_or(usize::MAX);
    if native < MIN_UNKNOWN_CONTEXT {
        return Err(GgufError::ShortContext {
            limit: native,
            minimum: MIN_UNKNOWN_CONTEXT,
        });
    }
    let per_token = kv_bytes_per_token(shape)?;
    if per_token == 0 {
        return Err(GgufError::Malformed(
            "attention shape".to_owned(),
            "the key-value cache uses zero bytes per token".to_owned(),
        ));
    }
    let available = budget_bytes
        .saturating_sub(file_size_bytes)
        .saturating_sub(UNKNOWN_MODEL_RUNTIME_RESERVE_BYTES);
    if available == 0 {
        return Err(GgufError::TooLittleMemory {
            limit: 0,
            minimum: MIN_UNKNOWN_CONTEXT,
        });
    }
    let by_budget = usize::try_from(u128::from(available) / per_token).unwrap_or(usize::MAX);
    let limit = native.min(max_context).min(by_budget);
    let limit = limit - limit % CONTEXT_ALIGNMENT;
    if limit < MIN_UNKNOWN_CONTEXT {
        return Err(GgufError::TooLittleMemory {
            limit,
            minimum: MIN_UNKNOWN_CONTEXT,
        });
    }
    Ok(limit)
}
