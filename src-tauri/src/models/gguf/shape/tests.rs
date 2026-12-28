use super::*;
use crate::models::gguf::testing::{array_header, string_payload, u32_payload};

fn bytes_and_entries(parts: &[(&str, u32, Vec<u8>)]) -> (Vec<u8>, Vec<Entry>) {
    let mut bytes = Vec::new();
    let mut entries = Vec::new();
    for (key, value_type, payload) in parts {
        entries.push(Entry {
            key: (*key).to_owned(),
            value_type: *value_type,
            offset: bytes.len(),
        });
        bytes.extend_from_slice(payload);
    }
    (bytes, entries)
}

fn base_scalar_parts() -> Vec<(&'static str, u32, Vec<u8>)> {
    vec![
        ("general.architecture", 8, string_payload("llama")),
        ("llama.context_length", 4, u32_payload(262_144)),
        ("llama.block_count", 4, u32_payload(2)),
        ("llama.attention.head_count", 4, u32_payload(4)),
        ("llama.embedding_length", 4, u32_payload(1024)),
    ]
}

#[test]
fn decode_at_rejects_an_array_without_reading_its_items() {
    let entry = Entry {
        key: "llama.block_count".to_owned(),
        value_type: 9,
        offset: 0,
    };

    assert!(matches!(
        decode_at(&array_header(0, u64::MAX), &entry),
        Err(GgufError::Malformed(_, _))
    ));
}

#[test]
fn shape_from_entries_rejects_an_array_architecture_without_decoding_it() {
    let parts = vec![("general.architecture", 9, array_header(0, u64::MAX))];
    let (bytes, entries) = bytes_and_entries(&parts);

    assert!(matches!(
        shape_from_entries(&bytes, &entries),
        Err(GgufError::Malformed(_, _))
    ));
}

#[test]
fn shape_from_entries_rejects_an_array_block_count_without_decoding_it() {
    let mut parts = base_scalar_parts();
    parts.remove(2);
    parts.push(("llama.block_count", 9, array_header(0, u64::MAX)));
    let (bytes, entries) = bytes_and_entries(&parts);

    assert!(matches!(
        shape_from_entries(&bytes, &entries),
        Err(GgufError::Malformed(_, _))
    ));
}

#[test]
fn shape_from_entries_rejects_a_nested_head_count_kv_array_without_decoding_it() {
    let mut parts = base_scalar_parts();
    let mut payload = array_header(9, 2);
    payload.extend_from_slice(&array_header(0, u64::MAX));
    parts.push(("llama.attention.head_count_kv", 9, payload));
    let (bytes, entries) = bytes_and_entries(&parts);

    assert!(matches!(
        shape_from_entries(&bytes, &entries),
        Err(GgufError::Malformed(_, _))
    ));
}

#[test]
fn shape_from_entries_rejects_a_non_integer_head_count_kv_array_without_decoding_it() {
    let mut parts = base_scalar_parts();
    parts.push(("llama.attention.head_count_kv", 9, array_header(8, 2)));
    let (bytes, entries) = bytes_and_entries(&parts);

    assert!(matches!(
        shape_from_entries(&bytes, &entries),
        Err(GgufError::Malformed(_, _))
    ));
}

#[test]
fn shape_from_entries_rejects_a_string_head_count_kv_without_decoding_it() {
    let mut parts = base_scalar_parts();
    parts.push(("llama.attention.head_count_kv", 8, Vec::new()));
    let (bytes, entries) = bytes_and_entries(&parts);

    assert!(matches!(
        shape_from_entries(&bytes, &entries),
        Err(GgufError::Malformed(_, _))
    ));
}
