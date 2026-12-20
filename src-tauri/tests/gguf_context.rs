use std::path::Path;

use earshot_lib::models::resolve_context_limit;

const UNKNOWN_SHA256: &str = "0000000000000000000000000000000000000000000000000000000000000000";

#[test]
fn a_smollm2_file_resolves_to_its_native_window() {
    let limit = resolve_context_limit(
        Path::new("tests/models/smollm2-135m-instruct-q4_k_m.gguf"),
        UNKNOWN_SHA256,
    )
    .unwrap();

    assert_eq!(limit, 8_192);
}

#[test]
fn a_retired_ministral_14b_is_capped_below_the_app_maximum() {
    let path = Path::new("tests/models/Ministral-3-14B-Instruct-2512-Q4_K_M.gguf");
    if !path.exists() {
        return;
    }
    let limit = resolve_context_limit(path, UNKNOWN_SHA256).unwrap();

    assert_eq!(limit, 15_248);
}

#[test]
fn a_high_key_value_gemma_12b_is_capped_below_the_app_maximum() {
    let path = Path::new("tests/models/gemma-4-12B-it-qat-UD-Q4_K_XL.gguf");
    if !path.exists() {
        return;
    }
    let limit = resolve_context_limit(path, UNKNOWN_SHA256).unwrap();

    assert_eq!(limit, 5_986);
}

#[test]
fn a_known_model_keeps_its_registry_limit() {
    let limit = resolve_context_limit(
        Path::new("tests/models/Ministral-3-8B-Instruct-2512-Q4_K_M.gguf"),
        "5dbc3647eb563b9f8d3c70ec3d906cce84b86bb35c5e0b8a36e7df3937ab7174",
    )
    .unwrap();

    assert_eq!(limit, 16_384);
}
