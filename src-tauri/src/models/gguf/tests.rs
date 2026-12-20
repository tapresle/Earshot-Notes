use super::testing::{
    HeadCountKvSpec, ShapeSpec, header_bytes, header_bytes_split, raw_header, string_payload,
    u32_payload, u64_payload,
};
use super::{
    GgufError, HeadCountKv, UNKNOWN_MODEL_MEMORY_BUDGET_BYTES, UNKNOWN_MODEL_RUNTIME_RESERVE_BYTES,
    kv_bytes_per_token, read_header, unknown_context_limit,
};

const MAX_CONTEXT: usize = 32_768;

fn parse(spec: &ShapeSpec) -> Result<super::AttentionShape, GgufError> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("model.gguf");
    std::fs::write(&path, header_bytes(spec)).unwrap();
    read_header(&path)
}

#[test]
fn reads_a_scalar_head_count_kv_and_the_native_window() {
    let shape = parse(&ShapeSpec::base()).unwrap();

    assert_eq!(shape.architecture, "llama");
    assert_eq!(shape.block_count, 2);
    assert_eq!(shape.head_count, 4);
    assert_eq!(shape.head_count_kv, HeadCountKv::Scalar(2));
    assert_eq!(shape.embedding_length, 1024);
    assert_eq!(shape.key_length, None);
    assert_eq!(shape.value_length, None);
    assert_eq!(shape.context_length, 262_144);
}

#[test]
fn reads_per_layer_head_count_kv() {
    let shape =
        parse(&ShapeSpec::base().with_kv(Some(HeadCountKvSpec::PerLayer(vec![1, 4])))).unwrap();

    assert_eq!(shape.head_count_kv, HeadCountKv::PerLayer(vec![1, 4]));
}

#[test]
fn falls_back_to_head_count_when_head_count_kv_is_absent() {
    let shape = parse(&ShapeSpec::base().with_kv(None)).unwrap();

    assert_eq!(shape.head_count_kv, HeadCountKv::Scalar(4));
}

#[test]
fn explicit_key_and_value_lengths_change_the_bytes_per_token() {
    let mut spec = ShapeSpec::base();
    spec.block_count = 1;
    spec.key_length = Some(64);
    spec.value_length = Some(32);
    let shape = parse(&spec).unwrap();

    assert_eq!(kv_bytes_per_token(&shape).unwrap(), 384);
}

#[test]
fn bytes_per_token_uses_the_derived_head_length_without_key_lengths() {
    let mut spec = ShapeSpec::base();
    spec.block_count = 3;
    spec.head_count_kv = Some(HeadCountKvSpec::PerLayer(vec![1, 2, 4]));
    let shape = parse(&spec).unwrap();

    assert_eq!(kv_bytes_per_token(&shape).unwrap(), (1 + 2 + 4) * 512 * 2);
}

#[test]
fn read_header_reads_the_file_and_ignores_trailing_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("model.gguf");
    std::fs::write(&path, header_bytes(&ShapeSpec::base())).unwrap();

    assert!(read_header(&path).is_ok());
}

#[test]
fn rejects_bad_magic() {
    let mut bytes = header_bytes(&ShapeSpec::base());
    bytes[0] = b'X';
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("model.gguf");
    std::fs::write(&path, bytes).unwrap();

    assert!(matches!(read_header(&path), Err(GgufError::NotAGguf)));
}

#[test]
fn rejects_gguf_version_one() {
    let entries = vec![(
        "general.architecture".to_owned(),
        8,
        string_payload("llama"),
    )];
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("model.gguf");
    std::fs::write(&path, raw_header(&entries, 1)).unwrap();

    assert!(matches!(read_header(&path), Err(GgufError::OldVersion(1))));
}

#[test]
fn rejects_a_truncated_header() {
    let bytes = header_bytes(&ShapeSpec::base());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("model.gguf");
    std::fs::write(&path, &bytes[..20]).unwrap();

    assert!(matches!(read_header(&path), Err(GgufError::Truncated)));
}

#[test]
fn rejects_a_missing_context_length() {
    let error = parse(&ShapeSpec::base().with_context(None)).unwrap_err();

    assert!(
        matches!(&error, GgufError::Missing(key) if key == "llama.context_length"),
        "{error:?}"
    );
}

#[test]
fn rejects_a_string_context_length() {
    let entries: Vec<(String, u32, Vec<u8>)> = vec![
        (
            "general.architecture".to_owned(),
            8,
            string_payload("llama"),
        ),
        (
            "llama.context_length".to_owned(),
            8,
            string_payload("262144"),
        ),
        ("llama.block_count".to_owned(), 4, u32_payload(2)),
        ("llama.attention.head_count".to_owned(), 4, u32_payload(4)),
        ("llama.embedding_length".to_owned(), 4, u32_payload(1024)),
    ];
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("model.gguf");
    std::fs::write(&path, raw_header(&entries, 2)).unwrap();

    assert!(matches!(
        read_header(&path),
        Err(GgufError::Malformed(_, _))
    ));
}

#[test]
fn rejects_an_unknown_value_type() {
    let entries = vec![("general.architecture".to_owned(), 99, Vec::new())];
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("model.gguf");
    std::fs::write(&path, raw_header(&entries, 2)).unwrap();

    assert!(matches!(
        read_header(&path),
        Err(GgufError::UnknownValueType(99))
    ));
}

#[test]
fn rejects_a_per_layer_head_count_kv_with_the_wrong_number_of_entries() {
    let error = parse(&ShapeSpec::base().with_kv(Some(HeadCountKvSpec::PerLayer(vec![1, 2, 4]))))
        .unwrap_err();

    assert!(matches!(&error, GgufError::Malformed(_, _)), "{error:?}");
}

#[test]
fn a_native_window_below_the_app_maximum_wins() {
    let shape = parse(&ShapeSpec::base().with_context(Some(8_192))).unwrap();

    assert_eq!(
        unknown_context_limit(
            &shape,
            1_000_000,
            UNKNOWN_MODEL_MEMORY_BUDGET_BYTES,
            MAX_CONTEXT,
        )
        .unwrap(),
        8_192
    );
}

#[test]
fn a_native_window_above_the_app_maximum_is_capped() {
    let shape = parse(&ShapeSpec::base()).unwrap();

    assert_eq!(
        unknown_context_limit(
            &shape,
            1_000_000,
            UNKNOWN_MODEL_MEMORY_BUDGET_BYTES,
            MAX_CONTEXT,
        )
        .unwrap(),
        MAX_CONTEXT
    );
}

#[test]
fn a_high_key_value_shape_is_capped_by_the_budget() {
    let mut spec = ShapeSpec::base();
    spec.block_count = 40;
    spec.head_count = 32;
    spec.head_count_kv = Some(HeadCountKvSpec::Scalar(8));
    spec.embedding_length = 4096;
    let shape = parse(&spec).unwrap();

    assert_eq!(
        unknown_context_limit(
            &shape,
            5 * 1024 * 1024 * 1024 + 1,
            UNKNOWN_MODEL_MEMORY_BUDGET_BYTES,
            MAX_CONTEXT,
        )
        .unwrap(),
        29_440
    );
}

#[test]
fn a_file_at_or_over_the_budget_fails() {
    let shape = parse(&ShapeSpec::base()).unwrap();

    assert!(matches!(
        unknown_context_limit(
            &shape,
            UNKNOWN_MODEL_MEMORY_BUDGET_BYTES,
            UNKNOWN_MODEL_MEMORY_BUDGET_BYTES,
            MAX_CONTEXT,
        ),
        Err(GgufError::OverBudget { .. })
    ));
}

#[test]
fn a_budget_allowance_below_the_minimum_fails() {
    let shape = parse(&ShapeSpec::base()).unwrap();
    let file_size =
        UNKNOWN_MODEL_MEMORY_BUDGET_BYTES - UNKNOWN_MODEL_RUNTIME_RESERVE_BYTES - 4096 * 4096 + 1;

    assert!(matches!(
        unknown_context_limit(
            &shape,
            file_size,
            UNKNOWN_MODEL_MEMORY_BUDGET_BYTES,
            MAX_CONTEXT,
        ),
        Err(GgufError::TooSmall { limit: 3840, .. })
    ));
}

#[test]
fn a_budget_allowance_at_the_minimum_passes() {
    let shape = parse(&ShapeSpec::base()).unwrap();
    let file_size =
        UNKNOWN_MODEL_MEMORY_BUDGET_BYTES - UNKNOWN_MODEL_RUNTIME_RESERVE_BYTES - 4096 * 4096;

    assert_eq!(
        unknown_context_limit(
            &shape,
            file_size,
            UNKNOWN_MODEL_MEMORY_BUDGET_BYTES,
            MAX_CONTEXT,
        )
        .unwrap(),
        4096
    );
}

#[test]
fn shape_metadata_after_a_tokenizer_entry_is_read() {
    let mut spec = ShapeSpec::base();
    spec.block_count = 1;
    spec.key_length = Some(64);
    spec.value_length = Some(32);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("model.gguf");
    std::fs::write(&path, header_bytes_split(&spec)).unwrap();

    let shape = read_header(&path).unwrap();

    assert_eq!(shape.block_count, 1);
    assert_eq!(shape.key_length, Some(64));
    assert_eq!(shape.value_length, Some(32));
    assert_eq!(kv_bytes_per_token(&shape).unwrap(), 384);
}

#[test]
fn an_absurd_block_count_is_rejected_instead_of_looping() {
    let entries: Vec<(String, u32, Vec<u8>)> = vec![
        (
            "general.architecture".to_owned(),
            8,
            string_payload("llama"),
        ),
        ("llama.context_length".to_owned(), 10, u64_payload(262_144)),
        ("llama.block_count".to_owned(), 10, u64_payload(u64::MAX)),
        ("llama.attention.head_count".to_owned(), 4, u32_payload(4)),
        ("llama.embedding_length".to_owned(), 4, u32_payload(1024)),
    ];
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("model.gguf");
    std::fs::write(&path, raw_header(&entries, 2)).unwrap();

    assert!(matches!(
        read_header(&path),
        Err(GgufError::Malformed(_, _))
    ));
}

fn nested_array_payload(depth: usize) -> Vec<u8> {
    let mut payload = Vec::new();
    payload.extend_from_slice(&0u32.to_le_bytes());
    payload.extend_from_slice(&1u64.to_le_bytes());
    payload.push(42);
    for _ in 1..depth {
        let mut wrapped = Vec::new();
        wrapped.extend_from_slice(&9u32.to_le_bytes());
        wrapped.extend_from_slice(&1u64.to_le_bytes());
        wrapped.extend_from_slice(&payload);
        payload = wrapped;
    }
    payload
}

fn shape_entries() -> Vec<(String, u32, Vec<u8>)> {
    vec![
        ("llama.context_length".to_owned(), 4, u32_payload(262_144)),
        ("llama.block_count".to_owned(), 4, u32_payload(2)),
        ("llama.attention.head_count".to_owned(), 4, u32_payload(4)),
        ("llama.embedding_length".to_owned(), 4, u32_payload(1024)),
    ]
}

#[test]
fn a_deeply_nested_array_in_unrelated_metadata_is_rejected() {
    let mut entries = vec![(
        "general.architecture".to_owned(),
        8,
        string_payload("llama"),
    )];
    entries.push(("general.tags".to_owned(), 9, nested_array_payload(10)));
    entries.extend(shape_entries());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("model.gguf");
    std::fs::write(&path, raw_header(&entries, 2)).unwrap();

    assert!(matches!(
        read_header(&path),
        Err(GgufError::Malformed(_, _))
    ));
}

#[test]
fn a_deeply_nested_array_under_tokenizer_is_rejected() {
    let mut entries = vec![(
        "general.architecture".to_owned(),
        8,
        string_payload("llama"),
    )];
    entries.push(("tokenizer.ggml.foo".to_owned(), 9, nested_array_payload(10)));
    entries.extend(shape_entries());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("model.gguf");
    std::fs::write(&path, raw_header(&entries, 2)).unwrap();

    assert!(matches!(
        read_header(&path),
        Err(GgufError::Malformed(_, _))
    ));
}

#[test]
fn an_array_of_arrays_in_unrelated_metadata_is_skipped() {
    let mut entries = vec![(
        "general.architecture".to_owned(),
        8,
        string_payload("llama"),
    )];
    entries.push(("general.tags".to_owned(), 9, nested_array_payload(2)));
    entries.extend(shape_entries());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("model.gguf");
    std::fs::write(&path, raw_header(&entries, 2)).unwrap();

    assert_eq!(read_header(&path).unwrap().block_count, 2);
}

#[test]
fn a_limit_that_is_not_a_multiple_of_256_rounds_down() {
    let shape = parse(&ShapeSpec::base().with_context(Some(8_449))).unwrap();

    assert_eq!(
        unknown_context_limit(
            &shape,
            1_000_000,
            UNKNOWN_MODEL_MEMORY_BUDGET_BYTES,
            MAX_CONTEXT,
        )
        .unwrap(),
        8_448
    );
}
