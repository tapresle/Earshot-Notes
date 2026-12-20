use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

pub const UNKNOWN_MODEL_MEMORY_BUDGET_BYTES: u64 = 10 * 1024 * 1024 * 1024;
pub const MIN_UNKNOWN_CONTEXT: usize = 4096;

const MAX_HEADER_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum GgufError {
    #[error("couldn't read the model header: {0}")]
    Io(#[from] io::Error),
    #[error("the file isn't a GGUF model")]
    NotAGguf,
    #[error("the GGUF header is truncated or needs more than 8 MiB")]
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
    TooSmall { limit: usize, minimum: usize },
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

impl HeadCountKv {
    fn for_layer(&self, layer: usize) -> u64 {
        match self {
            Self::Scalar(heads) => *heads,
            Self::PerLayer(heads) => heads[layer],
        }
    }
}

enum Value {
    Unsigned(u64),
    Signed(i64),
    Float,
    Bool,
    Text(String),
    Array(Vec<Value>),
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
    let mut metadata: HashMap<String, Value> = HashMap::new();
    for _ in 0..metadata_count {
        let key = reader.string()?;
        if key.starts_with("tokenizer.") {
            break;
        }
        let value_type = reader.u32()?;
        let value = read_value(&mut reader, value_type)?;
        metadata.insert(key, value);
    }
    shape_from_metadata(metadata)
}

fn read_value(reader: &mut Reader<'_>, value_type: u32) -> Result<Value, GgufError> {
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
        9 => {
            let item_type = reader.u32()?;
            let count = reader.u64()?;
            if count > reader.remaining() as u64 {
                return Err(GgufError::Truncated);
            }
            let mut items = Vec::with_capacity(count as usize);
            for _ in 0..count {
                items.push(read_value(reader, item_type)?);
            }
            Ok(Value::Array(items))
        }
        10 => Ok(Value::Unsigned(reader.u64()?)),
        11 => Ok(Value::Signed(reader.i64()?)),
        12 => {
            let _ = reader.f64()?;
            Ok(Value::Float)
        }
        other => Err(GgufError::UnknownValueType(other)),
    }
}

fn shape_from_metadata(metadata: HashMap<String, Value>) -> Result<AttentionShape, GgufError> {
    let architecture = match metadata.get("general.architecture") {
        Some(Value::Text(text)) if !text.is_empty() => text.clone(),
        Some(_) => {
            return Err(GgufError::Malformed(
                "general.architecture".to_owned(),
                "expected a non-empty string".to_owned(),
            ));
        }
        None => return Err(GgufError::Missing("general.architecture".to_owned())),
    };
    let key = |suffix: &str| format!("{architecture}.{suffix}");
    let positive = |suffix: &str| -> Result<u64, GgufError> {
        let name = key(suffix);
        match metadata.get(&name) {
            Some(value) => value.positive_int().ok_or_else(|| {
                GgufError::Malformed(name, "expected a positive integer".to_owned())
            }),
            None => Err(GgufError::Missing(name)),
        }
    };
    let block_count = positive("block_count")?;
    let head_count = positive("attention.head_count")?;
    let embedding_length = positive("embedding_length")?;
    let context_length = positive("context_length")?;
    let head_count_kv = match metadata.get(&key("attention.head_count_kv")) {
        None => HeadCountKv::Scalar(head_count),
        Some(Value::Unsigned(heads)) if *heads > 0 => HeadCountKv::Scalar(*heads),
        Some(Value::Signed(heads)) if *heads > 0 => {
            HeadCountKv::Scalar(u64::try_from(*heads).expect("positive"))
        }
        Some(Value::Array(items)) => {
            if items.len() as u64 != block_count {
                return Err(GgufError::Malformed(
                    key("attention.head_count_kv"),
                    "expected one entry per layer".to_owned(),
                ));
            }
            let mut heads = Vec::with_capacity(items.len());
            for item in items {
                heads.push(item.positive_int().ok_or_else(|| {
                    GgufError::Malformed(
                        key("attention.head_count_kv"),
                        "expected positive integers".to_owned(),
                    )
                })?);
            }
            HeadCountKv::PerLayer(heads)
        }
        Some(_) => {
            return Err(GgufError::Malformed(
                key("attention.head_count_kv"),
                "expected a positive integer or an array of positive integers".to_owned(),
            ));
        }
    };
    let optional = |suffix: &str| -> Result<Option<u64>, GgufError> {
        let name = key(suffix);
        match metadata.get(&name) {
            Some(value) => value.positive_int().map(Some).ok_or_else(|| {
                GgufError::Malformed(name, "expected a positive integer".to_owned())
            }),
            None => Ok(None),
        }
    };
    Ok(AttentionShape {
        architecture: architecture.clone(),
        block_count,
        head_count,
        head_count_kv,
        embedding_length,
        key_length: optional("attention.key_length")?,
        value_length: optional("attention.value_length")?,
        context_length,
    })
}

pub fn kv_bytes_per_token(shape: &AttentionShape) -> u128 {
    let head_length = shape.embedding_length.div_ceil(shape.head_count);
    let key_length = u128::from(shape.key_length.unwrap_or(head_length));
    let value_length = u128::from(shape.value_length.unwrap_or(head_length));
    (0..shape.block_count).fold(0u128, |total, layer| {
        total
            + u128::from(shape.head_count_kv.for_layer(layer as usize))
                * (key_length + value_length)
                * 2
    })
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
    let per_token = kv_bytes_per_token(shape);
    if per_token == 0 {
        return Err(GgufError::Malformed(
            "attention shape".to_owned(),
            "the key-value cache uses zero bytes per token".to_owned(),
        ));
    }
    let by_budget = usize::try_from((u128::from(budget_bytes - file_size_bytes)) / per_token)
        .unwrap_or(usize::MAX);
    let limit = usize::try_from(shape.context_length)
        .unwrap_or(usize::MAX)
        .min(max_context)
        .min(by_budget);
    if limit < MIN_UNKNOWN_CONTEXT {
        return Err(GgufError::TooSmall {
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
