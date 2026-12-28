use std::sync::atomic::AtomicBool;

use super::*;
use crate::commands::pick::fake::FakePicker;
use crate::models::WHISPER_TURBO;
use crate::models::gguf::testing::{ShapeSpec, header_bytes};

fn import_without_watching(
    picker: &FakePicker,
    models_dir: &Path,
    store: &Store,
) -> CommandResult<Option<ModelRecord>> {
    let cancelled = AtomicBool::new(false);
    import_picked(picker, models_dir, store, &Watch::new(&cancelled, &|_| {}))
}

#[test]
fn imports_the_model_file_the_dialog_points_to() {
    let source_dir = tempfile::tempdir().unwrap();
    let models_dir = tempfile::tempdir().unwrap();
    let source = source_dir.path().join("tiny.gguf");
    std::fs::write(&source, header_bytes(&ShapeSpec::base())).unwrap();
    let store = Store::open_in_memory().unwrap();
    let picker = FakePicker::choosing(&source);

    let model = import_without_watching(&picker, models_dir.path(), &store)
        .unwrap()
        .unwrap();

    assert_eq!(store.selected_model().unwrap(), Some(model.clone()));
    assert!(std::path::Path::new(&model.file_path).starts_with(models_dir.path()));
    assert_eq!(*picker.asked.borrow(), ["model file"]);
}

#[test]
fn imports_nothing_when_the_file_dialog_is_cancelled() {
    let models_dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();

    let model =
        import_without_watching(&FakePicker::cancelling(), models_dir.path(), &store).unwrap();

    assert_eq!(model, None);
    assert_eq!(store.selected_model().unwrap(), None);
}

#[test]
fn refuses_a_chosen_file_that_is_not_a_model() {
    let source_dir = tempfile::tempdir().unwrap();
    let models_dir = tempfile::tempdir().unwrap();
    let source = source_dir.path().join("notes.gguf");
    std::fs::write(&source, b"plain text").unwrap();
    let store = Store::open_in_memory().unwrap();

    let error = import_without_watching(&FakePicker::choosing(&source), models_dir.path(), &store)
        .unwrap_err();

    assert_eq!(error.kind, ErrorKind::Invalid);
}

#[test]
fn a_model_that_cannot_be_opened_is_unavailable_and_not_invalid() {
    let missing = std::io::Error::from(std::io::ErrorKind::NotFound);

    let error = CommandError::from(ImportError::Unusable(UnusableModel::Io(missing)));

    assert_eq!(error.kind, ErrorKind::Unavailable);
}

#[test]
fn refuses_a_chosen_model_that_the_app_cannot_use() {
    let source_dir = tempfile::tempdir().unwrap();
    let models_dir = tempfile::tempdir().unwrap();
    let source = source_dir.path().join("short.gguf");
    let spec = ShapeSpec::base().with_context(Some(2_048));
    std::fs::write(&source, header_bytes(&spec)).unwrap();
    let store = Store::open_in_memory().unwrap();

    let error = import_without_watching(&FakePicker::choosing(&source), models_dir.path(), &store)
        .unwrap_err();

    assert_eq!(error.kind, ErrorKind::Invalid);
    assert_eq!(
        error.message,
        "this model can read too little text at once to work with a meeting"
    );
}

#[test]
fn names_the_variant_in_a_repository_of_several_models() {
    let source = serde_json::to_value(HuggingFaceSource::naming_variant(&WHISPER_TURBO)).unwrap();

    assert_eq!(
        source,
        json!({
            "repo": "ggerganov/whisper.cpp",
            "quantization": "Q5_0",
            "revision": "98aa99a0a9db05ae2342309f5096248665f7cba3",
            "variant": "large-v3-turbo-q5_0",
        })
    );
}

#[test]
fn a_cancelled_import_gives_no_model_and_no_error() {
    let source_dir = tempfile::tempdir().unwrap();
    let models_dir = tempfile::tempdir().unwrap();
    let source = source_dir.path().join("tiny.gguf");
    std::fs::write(&source, header_bytes(&ShapeSpec::base())).unwrap();
    let store = Store::open_in_memory().unwrap();
    let cancelled = AtomicBool::new(true);
    let watch = Watch::new(&cancelled, &|_| {});

    let picker = FakePicker::choosing(&source);
    let model = import_picked(&picker, models_dir.path(), &store, &watch).unwrap();

    assert_eq!(model, None);
    assert_eq!(store.list_models().unwrap(), []);
}

#[test]
fn names_the_import_and_its_step_in_each_progress_event() {
    let progress = |step| serde_json::to_value(ImportProgress { import_id: 7, step }).unwrap();

    assert_eq!(
        progress(Step::Waiting),
        json!({ "importId": 7, "step": "waiting" })
    );
    assert_eq!(
        progress(Step::Checking { done: 1, total: 4 }),
        json!({ "importId": 7, "step": "checking", "done": 1, "total": 4 })
    );
    assert_eq!(
        progress(Step::Copying { done: 2, total: 4 }),
        json!({ "importId": 7, "step": "copying", "done": 2, "total": 4 })
    );
}
