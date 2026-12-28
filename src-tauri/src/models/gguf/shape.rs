use super::reader::{Reader, Value, is_integer_type, read_value, skip_value};
use super::{AttentionShape, GgufError, HeadCountKv};

const ARCHITECTURE: &str = "general.architecture";
const ARRAY_TYPE: u32 = 9;
const TEXT_TYPE: u32 = 8;
const MAX_BLOCK_COUNT: u64 = 512;
const MAX_HEAD_COUNT: u64 = 512;
const MAX_EMBEDDING_LENGTH: u64 = 32_768;
const MAX_KEY_VALUE_LENGTH: u64 = 32_768;
const MAX_CONTEXT_LENGTH: u64 = 16_777_216;

pub(super) struct Entry {
    pub(super) key: String,
    pub(super) value_type: u32,
    pub(super) offset: usize,
}

pub(super) fn parse(bytes: &[u8]) -> Result<AttentionShape, GgufError> {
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

pub(super) fn decode_at(bytes: &[u8], entry: &Entry) -> Result<Value, GgufError> {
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

pub(super) fn shape_from_entries(
    bytes: &[u8],
    entries: &[Entry],
) -> Result<AttentionShape, GgufError> {
    let model = ModelEntries {
        bytes,
        entries,
        architecture: architecture(bytes, entries)?,
    };
    let block_count = model.integer("block_count", MAX_BLOCK_COUNT)?;
    let head_count = model.integer("attention.head_count", MAX_HEAD_COUNT)?;
    let embedding_length = model.integer("embedding_length", MAX_EMBEDDING_LENGTH)?;
    let context_length = model.integer("context_length", MAX_CONTEXT_LENGTH)?;
    let head_count_kv = model
        .head_count_kv(block_count)?
        .unwrap_or(HeadCountKv::Scalar(head_count));
    let key_length = model.optional_integer("attention.key_length", MAX_KEY_VALUE_LENGTH)?;
    let value_length = model.optional_integer("attention.value_length", MAX_KEY_VALUE_LENGTH)?;
    Ok(AttentionShape {
        architecture: model.architecture,
        block_count,
        head_count,
        head_count_kv,
        embedding_length,
        key_length,
        value_length,
        context_length,
    })
}

fn architecture(bytes: &[u8], entries: &[Entry]) -> Result<String, GgufError> {
    let entry =
        find(entries, ARCHITECTURE).ok_or_else(|| GgufError::Missing(ARCHITECTURE.to_owned()))?;
    if entry.value_type == TEXT_TYPE
        && let Value::Text(text) = decode_at(bytes, entry)?
        && !text.is_empty()
    {
        return Ok(text);
    }
    Err(malformed(entry, "expected a non-empty string"))
}

fn find<'a>(entries: &'a [Entry], key: &str) -> Option<&'a Entry> {
    entries.iter().find(|entry| entry.key == key)
}

fn malformed(entry: &Entry, reason: &str) -> GgufError {
    GgufError::Malformed(entry.key.clone(), reason.to_owned())
}

fn bounded_integer(
    bytes: &[u8],
    entry: &Entry,
    maximum: u64,
    expected: &str,
) -> Result<u64, GgufError> {
    if !is_integer_type(entry.value_type) {
        return Err(malformed(entry, expected));
    }
    let value = decode_at(bytes, entry)?
        .positive_int()
        .ok_or_else(|| malformed(entry, expected))?;
    if value > maximum {
        return Err(malformed(
            entry,
            &format!("expected an integer of at most {maximum}"),
        ));
    }
    Ok(value)
}

struct ModelEntries<'a> {
    bytes: &'a [u8],
    entries: &'a [Entry],
    architecture: String,
}

impl ModelEntries<'_> {
    fn key(&self, suffix: &str) -> String {
        format!("{}.{suffix}", self.architecture)
    }

    fn integer(&self, suffix: &str, maximum: u64) -> Result<u64, GgufError> {
        self.optional_integer(suffix, maximum)?
            .ok_or_else(|| GgufError::Missing(self.key(suffix)))
    }

    fn optional_integer(&self, suffix: &str, maximum: u64) -> Result<Option<u64>, GgufError> {
        find(self.entries, &self.key(suffix))
            .map(|entry| bounded_integer(self.bytes, entry, maximum, "expected a positive integer"))
            .transpose()
    }

    fn head_count_kv(&self, block_count: u64) -> Result<Option<HeadCountKv>, GgufError> {
        let Some(entry) = find(self.entries, &self.key("attention.head_count_kv")) else {
            return Ok(None);
        };
        if entry.value_type == ARRAY_TYPE {
            let heads = decode_head_count_kv_array(self.bytes, entry, block_count)?;
            return Ok(Some(HeadCountKv::PerLayer(heads)));
        }
        let heads = bounded_integer(
            self.bytes,
            entry,
            MAX_HEAD_COUNT,
            "expected a positive integer or an array of positive integers",
        )?;
        Ok(Some(HeadCountKv::Scalar(heads)))
    }
}
