use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

pub const UNKNOWN_MODEL_MEMORY_BUDGET_BYTES: u64 = 10 * 1024 * 1024 * 1024;
pub const UNKNOWN_MODEL_RUNTIME_RESERVE_BYTES: u64 = 512 * 1024 * 1024;
pub const MIN_UNKNOWN_CONTEXT: usize = 4096;

const MAX_HEADER_BYTES: usize = 64 * 1024 * 1024;
const CONTEXT_ALIGNMENT: usize = 256;
const MAX_BLOCK_COUNT: u64 = 512;
const MAX_HEAD_COUNT: u64 = 512;
const MAX_EMBEDDING_LENGTH: u64 = 32_768;
const MAX_KEY_VALUE_LENGTH: u64 = 32_768;
const MAX_CONTEXT_LENGTH: u64 = 16_777_216;
const MAX_ARRAY_DEPTH: usize = 4;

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

enum Value {
    Unsigned(u64),
    Signed(i64),
    Float,
    Bool,
    Text(String),
}

fn is_integer_type(value_type: u32) -> bool {
    matches!(value_type, 0 | 1 | 2 | 3 | 4 | 5 | 10 | 11)
}

impl Value {
    fn positive_int(&self) -> Option<u64> {
        match self {
            Self::Unsigned(value) if *value > 0 => Some(*value),
            Self::Signed(value) if *value > 0 => Some(u64::try_from(*value).ok()?),
            _ => None,
        }
    }
}

pub fn read_header(path: &Path) -> Result<AttentionShape, GgufError> {
    let file = File::open(path)?;
    let mut bytes = Vec::new();
    file.take(MAX_HEADER_BYTES as u64).read_to_end(&mut bytes)?;
    parse(&bytes)
}

struct Entry {
    key: String,
    value_type: u32,
    offset: usize,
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

fn decode_at(bytes: &[u8], entry: &Entry) -> Result<Value, GgufError> {
    let mut reader = Reader {
        bytes,
        offset: entry.offset,
    };
    read_value(&mut reader, entry.value_type, &entry.key)
}

fn decode_head_count_kv_array(
    bytes: &[u8],
    entry: &Entry,
    block_count: u64,
) -> Result<Vec<u64>, GgufError> {
    let mut reader = Reader {
        bytes,
        offset: entry.offset,
    };
    let item_type = reader.u32()?;
    let count = reader.u64()?;
    if !is_integer_type(item_type) {
        return Err(GgufError::Malformed(
            entry.key.clone(),
            "expected an array of positive integers".to_owned(),
        ));
    }
    if count != block_count {
        return Err(GgufError::Malformed(
            entry.key.clone(),
            "expected one entry per layer".to_owned(),
        ));
    }
    if count > reader.remaining() as u64 {
        return Err(GgufError::Truncated);
    }
    let mut heads = Vec::with_capacity(usize::try_from(count).expect("block_count is bounded"));
    for _ in 0..count {
        let heads_for_layer = read_value(&mut reader, item_type, &entry.key)?
            .positive_int()
            .ok_or_else(|| {
                GgufError::Malformed(entry.key.clone(), "expected positive integers".to_owned())
            })?;
        if heads_for_layer > MAX_HEAD_COUNT {
            return Err(GgufError::Malformed(
                entry.key.clone(),
                format!("expected an integer of at most {MAX_HEAD_COUNT}"),
            ));
        }
        heads.push(heads_for_layer);
    }
    Ok(heads)
}

fn read_value(reader: &mut Reader<'_>, value_type: u32, label: &str) -> Result<Value, GgufError> {
    match value_type {
        0 => Ok(Value::Unsigned(u64::from(reader.u8()?))),
        1 => Ok(Value::Signed(i64::from(reader.i8()?))),
        2 => Ok(Value::Unsigned(u64::from(reader.u16()?))),
        3 => Ok(Value::Signed(i64::from(reader.i16()?))),
        4 => Ok(Value::Unsigned(u64::from(reader.u32()?))),
        5 => Ok(Value::Signed(i64::from(reader.i32()?))),
        6 => {
            let _ = reader.f32()?;
            Ok(Value::Float)
        }
        7 => {
            let _ = reader.take(1)?;
            Ok(Value::Bool)
        }
        8 => Ok(Value::Text(reader.string()?)),
        9 => Err(GgufError::Malformed(
            label.to_owned(),
            "expected a scalar value".to_owned(),
        )),
        10 => Ok(Value::Unsigned(reader.u64()?)),
        11 => Ok(Value::Signed(reader.i64()?)),
        12 => {
            let _ = reader.f64()?;
            Ok(Value::Float)
        }
        other => Err(GgufError::UnknownValueType(other)),
    }
}

fn skip_value(reader: &mut Reader<'_>, value_type: u32, depth: usize) -> Result<(), GgufError> {
    match value_type {
        0 | 1 | 7 => reader.skip(1),
        2 | 3 => reader.skip(2),
        4..=6 => reader.skip(4),
        10..=12 => reader.skip(8),
        8 => {
            let length = usize::try_from(reader.u64()?).map_err(|_| GgufError::Truncated)?;
            reader.skip(length)
        }
        9 => {
            if depth >= MAX_ARRAY_DEPTH {
                return Err(GgufError::Malformed(
                    "GGUF metadata".to_owned(),
                    format!("array nesting exceeds {MAX_ARRAY_DEPTH} levels"),
                ));
            }
            let item_type = reader.u32()?;
            let count = reader.u64()?;
            if count > reader.remaining() as u64 {
                return Err(GgufError::Truncated);
            }
            for _ in 0..count {
                skip_value(reader, item_type, depth + 1)?;
            }
            Ok(())
        }
        other => Err(GgufError::UnknownValueType(other)),
    }
}

fn shape_from_entries(bytes: &[u8], entries: &[Entry]) -> Result<AttentionShape, GgufError> {
    let find = |name: &str| -> Option<&Entry> { entries.iter().find(|entry| entry.key == name) };
    let architecture = match find("general.architecture") {
        Some(entry) => {
            if entry.value_type != 8 {
                return Err(GgufError::Malformed(
                    "general.architecture".to_owned(),
                    "expected a non-empty string".to_owned(),
                ));
            }
            match decode_at(bytes, entry)? {
                Value::Text(text) if !text.is_empty() => text,
                _ => {
                    return Err(GgufError::Malformed(
                        "general.architecture".to_owned(),
                        "expected a non-empty string".to_owned(),
                    ));
                }
            }
        }
        None => return Err(GgufError::Missing("general.architecture".to_owned())),
    };
    let key = |suffix: &str| format!("{architecture}.{suffix}");
    let positive = |suffix: &str| -> Result<u64, GgufError> {
        let name = key(suffix);
        match find(&name) {
            Some(entry) => {
                if !is_integer_type(entry.value_type) {
                    return Err(GgufError::Malformed(
                        name,
                        "expected a positive integer".to_owned(),
                    ));
                }
                decode_at(bytes, entry)?.positive_int().ok_or_else(|| {
                    GgufError::Malformed(name, "expected a positive integer".to_owned())
                })
            }
            None => Err(GgufError::Missing(name)),
        }
    };
    let bounded = |suffix: &str, maximum: u64| -> Result<u64, GgufError> {
        let name = key(suffix);
        let value = positive(suffix)?;
        if value > maximum {
            return Err(GgufError::Malformed(
                name,
                format!("expected an integer of at most {maximum}"),
            ));
        }
        Ok(value)
    };
    let block_count = bounded("block_count", MAX_BLOCK_COUNT)?;
    let head_count = bounded("attention.head_count", MAX_HEAD_COUNT)?;
    let embedding_length = bounded("embedding_length", MAX_EMBEDDING_LENGTH)?;
    let context_length = bounded("context_length", MAX_CONTEXT_LENGTH)?;
    let head_count_kv = match find(&key("attention.head_count_kv")) {
        None => HeadCountKv::Scalar(head_count),
        Some(entry) => match entry.value_type {
            9 => HeadCountKv::PerLayer(decode_head_count_kv_array(bytes, entry, block_count)?),
            _ if is_integer_type(entry.value_type) => {
                let heads = decode_at(bytes, entry)?.positive_int().ok_or_else(|| {
                    GgufError::Malformed(
                        key("attention.head_count_kv"),
                        "expected a positive integer or an array of positive integers".to_owned(),
                    )
                })?;
                if heads > MAX_HEAD_COUNT {
                    return Err(GgufError::Malformed(
                        key("attention.head_count_kv"),
                        format!("expected an integer of at most {MAX_HEAD_COUNT}"),
                    ));
                }
                HeadCountKv::Scalar(heads)
            }
            _ => {
                return Err(GgufError::Malformed(
                    key("attention.head_count_kv"),
                    "expected a positive integer or an array of positive integers".to_owned(),
                ));
            }
        },
    };
    let optional_bounded = |suffix: &str| -> Result<Option<u64>, GgufError> {
        let name = key(suffix);
        match find(&name) {
            Some(entry) => {
                if !is_integer_type(entry.value_type) {
                    return Err(GgufError::Malformed(
                        name.clone(),
                        "expected a positive integer".to_owned(),
                    ));
                }
                let length = decode_at(bytes, entry)?.positive_int().ok_or_else(|| {
                    GgufError::Malformed(name.clone(), "expected a positive integer".to_owned())
                })?;
                if length > MAX_KEY_VALUE_LENGTH {
                    return Err(GgufError::Malformed(
                        name,
                        format!("expected an integer of at most {MAX_KEY_VALUE_LENGTH}"),
                    ));
                }
                Ok(Some(length))
            }
            None => Ok(None),
        }
    };
    Ok(AttentionShape {
        architecture: architecture.clone(),
        block_count,
        head_count,
        head_count_kv,
        embedding_length,
        key_length: optional_bounded("attention.key_length")?,
        value_length: optional_bounded("attention.value_length")?,
        context_length,
    })
}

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

struct Reader<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl Reader<'_> {
    fn remaining(&self) -> usize {
        self.bytes.len().saturating_sub(self.offset)
    }

    fn take(&mut self, length: usize) -> Result<&[u8], GgufError> {
        let end = self
            .offset
            .checked_add(length)
            .ok_or(GgufError::Truncated)?;
        if end > self.bytes.len() {
            return Err(GgufError::Truncated);
        }
        let slice = &self.bytes[self.offset..end];
        self.offset = end;
        Ok(slice)
    }

    fn skip(&mut self, length: usize) -> Result<(), GgufError> {
        self.take(length)?;
        Ok(())
    }

    fn u8(&mut self) -> Result<u8, GgufError> {
        Ok(self.take(1)?[0])
    }

    fn i8(&mut self) -> Result<i8, GgufError> {
        Ok(i8::from_le_bytes([self.u8()?]))
    }

    fn u16(&mut self) -> Result<u16, GgufError> {
        Ok(u16::from_le_bytes(
            self.take(2)?.try_into().expect("two bytes"),
        ))
    }

    fn i16(&mut self) -> Result<i16, GgufError> {
        Ok(i16::from_le_bytes(
            self.take(2)?.try_into().expect("two bytes"),
        ))
    }

    fn u32(&mut self) -> Result<u32, GgufError> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().expect("four bytes"),
        ))
    }

    fn i32(&mut self) -> Result<i32, GgufError> {
        Ok(i32::from_le_bytes(
            self.take(4)?.try_into().expect("four bytes"),
        ))
    }

    fn u64(&mut self) -> Result<u64, GgufError> {
        Ok(u64::from_le_bytes(
            self.take(8)?.try_into().expect("eight bytes"),
        ))
    }

    fn i64(&mut self) -> Result<i64, GgufError> {
        Ok(i64::from_le_bytes(
            self.take(8)?.try_into().expect("eight bytes"),
        ))
    }

    fn f32(&mut self) -> Result<f32, GgufError> {
        Ok(f32::from_le_bytes(
            self.take(4)?.try_into().expect("four bytes"),
        ))
    }

    fn f64(&mut self) -> Result<f64, GgufError> {
        Ok(f64::from_le_bytes(
            self.take(8)?.try_into().expect("eight bytes"),
        ))
    }

    fn string(&mut self) -> Result<String, GgufError> {
        let length = usize::try_from(self.u64()?).map_err(|_| GgufError::Truncated)?;
        Ok(String::from_utf8_lossy(self.take(length)?).into_owned())
    }
}

#[cfg(test)]
pub(crate) mod testing;

#[cfg(test)]
mod tests;
