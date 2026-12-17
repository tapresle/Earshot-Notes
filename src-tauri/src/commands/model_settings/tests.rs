use super::*;
use crate::store::ModelSource;

fn record(id: &str) -> ModelRecord {
    ModelRecord {
        id: id.into(),
        display_name: "Model".into(),
        file_path: "/models/m.gguf".into(),
        size_bytes: 1,
        sha256: "abc".into(),
        source: ModelSource::Import,
        source_url: None,
        version: None,
        min_runtime: None,
        added_at: 0,
    }
}

#[test]
fn installed_models_carry_their_hugging_face_source_when_known() {
    let known = InstalledModel {
        hugging_face: models::known_by_id("qwen3.5-9b-q4_k_m").map(Into::into),
        model: record("qwen3.5-9b-q4_k_m"),
    };
    let imported = InstalledModel {
        hugging_face: models::known_by_id("local-abc").map(Into::into),
        model: record("local-abc"),
    };

    let known = serde_json::to_value(known).unwrap();
    assert_eq!(known["displayName"], "Model");
    assert_eq!(
        known["huggingFace"],
        serde_json::json!({
            "repo": "unsloth/Qwen3.5-9B-GGUF",
            "quantization": "Q4_K_M",
            "revision": "99a1b2185534379e6e8b5ec869da25d3e7b3f73c",
        })
    );
    assert_eq!(
        serde_json::to_value(imported).unwrap()["huggingFace"],
        serde_json::Value::Null
    );
}

#[test]
fn keeps_the_model_loaded_five_minutes_until_you_choose_otherwise() {
    let store = Store::open_in_memory().unwrap();
    assert_eq!(
        keep_model_loaded_in(&store).unwrap(),
        KeepLoaded::FiveMinutes
    );

    store
        .set_setting(KEEP_MODEL_LOADED, Some(KeepLoaded::Always.as_setting()))
        .unwrap();

    assert_eq!(keep_model_loaded_in(&store).unwrap(), KeepLoaded::Always);
    assert_eq!(
        serde_json::to_value(KeepLoaded::FifteenMinutes).unwrap(),
        serde_json::json!("fifteenMinutes")
    );
}
