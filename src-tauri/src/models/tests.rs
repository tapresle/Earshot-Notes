use std::time::Duration;

use super::import::import;
use super::testing::fake_gguf;
use super::*;
use crate::models::gguf::testing::{HeadCountKvSpec, ShapeSpec, header_bytes};

#[test]
fn removes_the_file_and_the_record() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = dir.path().join("models");
    let source = fake_gguf(dir.path(), "m.gguf", b"weights");
    let record = import(&source, &models, &store, &[]).unwrap();

    let removed = remove(&record.id, &models, &store).unwrap();

    assert_eq!(removed, record);
    assert!(!Path::new(&record.file_path).exists());
    assert!(source.exists(), "the original file is left alone");
    assert!(store.list_models().unwrap().is_empty());
    assert_eq!(store.selected_model().unwrap(), None);
}

#[test]
fn a_removal_waits_for_a_file_that_is_being_saved() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let source = fake_gguf(dir.path(), "m.gguf", b"old");
    let models = dir.path().join("models");
    let model = import(&source, &models, &store, &[]).unwrap();
    let file = Path::new(&model.file_path);

    std::thread::scope(|scope| {
        let saving = file_place::save_alone();
        let removal = scope.spawn(|| remove(&model.id, &models, &store).unwrap());
        std::thread::sleep(Duration::from_millis(100));
        assert!(file.exists(), "the removal did not wait for its turn");
        std::fs::write(file, b"new").unwrap();
        store.save_model(&model).unwrap();
        drop(saving);
        removal.join().unwrap();
    });

    assert!(!file.exists());
    assert_eq!(store.list_models().unwrap(), vec![]);
}

#[test]
fn forgets_a_model_whose_file_is_already_gone() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = dir.path().join("models");
    let record = import(&fake_gguf(dir.path(), "m.gguf", b"w"), &models, &store, &[]).unwrap();
    std::fs::remove_file(&record.file_path).unwrap();

    remove(&record.id, &models, &store).unwrap();

    assert!(store.list_models().unwrap().is_empty());
}

#[test]
fn never_deletes_a_file_outside_the_models_folder() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = dir.path().join("models");
    std::fs::create_dir_all(&models).unwrap();
    let outside = fake_gguf(dir.path(), "outside.gguf", b"keep");
    let sneaky = models.join("..").join("outside.gguf");
    let record = store
        .save_model(&ModelRecord {
            id: "elsewhere".into(),
            display_name: "Elsewhere".into(),
            file_path: sneaky.to_string_lossy().into_owned(),
            size_bytes: 8,
            sha256: "e".repeat(64),
            source: ModelSource::Import,
            source_url: None,
            version: None,
            min_runtime: None,
            added_at: 0,
        })
        .unwrap();

    remove(&record.id, &models, &store).unwrap();

    assert!(outside.exists());
    assert!(store.list_models().unwrap().is_empty());
}

#[test]
fn refuses_to_remove_an_unknown_model() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();

    assert!(matches!(
        remove("ghost", dir.path(), &store),
        Err(RemoveError::Store(StoreError::ModelNotFound(_)))
    ));
}

#[test]
fn hashes_files_with_standard_sha256() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("abc");
    std::fs::write(&path, b"abc").unwrap();

    assert_eq!(
        sha256_file(&path).unwrap(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn known_models_are_pinned_and_distinct() {
    let mut ids = std::collections::HashSet::new();
    let mut files = std::collections::HashSet::new();
    for model in KNOWN_MODELS {
        assert!(ids.insert(model.id), "duplicate id {}", model.id);
        assert!(
            files.insert(model.file_name),
            "duplicate file {}",
            model.file_name
        );
        assert_eq!(model.revision.len(), 40, "{} must pin a commit", model.id);
        assert!(
            model.version.contains(&model.revision[..7]),
            "{}'s version must name its revision",
            model.id
        );
        assert_eq!(model.sha256.len(), 64, "{} needs a sha256", model.id);
        assert!(
            model
                .sha256
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        );
        assert_eq!(model.min_runtime, RUNTIME_VERSION);
        assert!(
            (1..=MAX_CONTEXT).contains(&model.context_limit),
            "{}",
            model.id
        );
        assert!(!model.description.is_empty());
        assert!(
            model.file_name.contains(model.quantization),
            "{} quantization doesn't match its file",
            model.id
        );
    }
    assert_eq!(KNOWN_MODELS[0], QWEN_3_5_4B);
}

#[test]
fn known_models_are_listed_recommended_first_then_by_size() {
    let keys: Vec<_> = KNOWN_MODELS
        .iter()
        .map(|m| display_order(m.id, m.size_bytes))
        .collect();

    assert!(keys.is_sorted(), "reorder KNOWN_MODELS: {keys:?}");
}

#[test]
fn sorts_installed_models_recommended_first_then_by_size() {
    let model = |id: &str, size_bytes: i64| ModelRecord {
        id: id.into(),
        display_name: id.into(),
        file_path: String::new(),
        size_bytes,
        sha256: String::new(),
        source: ModelSource::Import,
        source_url: None,
        version: None,
        min_runtime: None,
        added_at: 0,
    };
    let mut models = [
        model("local-big", 9_000_000_000),
        model(QWEN_3_5_4B.id, QWEN_3_5_4B.size_bytes as i64),
        model("local-small", 1_000),
    ];

    sort_for_display(&mut models);

    assert_eq!(
        models.map(|m| m.id),
        [QWEN_3_5_4B.id, "local-small", "local-big"]
    );
}

#[test]
fn links_to_the_repository_page() {
    assert_eq!(
        known_by_id("qwen3.5-9b-q4_k_m")
            .map(KnownModel::page_url)
            .as_deref(),
        Some("https://huggingface.co/unsloth/Qwen3.5-9B-GGUF")
    );
    assert_eq!(known_by_id("local-abc123"), None);
}

#[test]
fn resolve_context_limit_uses_the_registry_without_reading_the_file() {
    let missing = Path::new("/definitely/not/a/model.gguf");

    assert_eq!(
        resolve_context_limit(missing, MINISTRAL_3_8B.sha256).unwrap(),
        16_384
    );
    assert_eq!(
        resolve_context_limit(missing, QWEN_3_5_4B.sha256).unwrap(),
        MAX_CONTEXT
    );
}

#[test]
fn resolve_context_limit_measures_an_unlisted_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("imported.gguf");
    let mut spec = ShapeSpec::base();
    spec.block_count = 40;
    spec.head_count = 32;
    spec.head_count_kv = Some(HeadCountKvSpec::Scalar(8));
    spec.embedding_length = 4096;
    std::fs::write(&path, header_bytes(&spec)).unwrap();

    assert_eq!(
        resolve_context_limit(&path, &"0".repeat(64)).unwrap(),
        MAX_CONTEXT
    );
}

#[test]
fn resolve_context_limit_refuses_a_file_without_a_gguf_header() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("not-a-model.gguf");
    std::fs::write(&path, b"hello").unwrap();

    let message = resolve_context_limit(&path, &"0".repeat(64))
        .unwrap_err()
        .to_string();

    assert_eq!(
        message,
        "Earshot Notes can't read this model file. It may be damaged or a kind that isn't supported"
    );
}

#[test]
fn runtime_version_matches_the_llama_dependency() {
    let manifest = std::fs::read_to_string("Cargo.toml").unwrap();

    assert!(
        manifest.contains(&format!(
            "llama-cpp-2 = {{ version = \"={RUNTIME_VERSION}\""
        )),
        "update RUNTIME_VERSION to match Cargo.toml"
    );
}
