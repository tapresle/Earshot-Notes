use super::*;
use crate::models::gguf::testing::{ShapeSpec, header_bytes};

fn model_file(dir: &Path, spec: &ShapeSpec, size: u64) -> std::path::PathBuf {
    let path = dir.join("private-name.gguf");
    std::fs::write(&path, header_bytes(spec)).unwrap();
    std::fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_len(size)
        .unwrap();
    path
}

#[test]
fn a_model_that_fits_has_a_context_limit() {
    let dir = tempfile::tempdir().unwrap();
    let path = model_file(dir.path(), &ShapeSpec::base(), 1_000_000);

    assert_eq!(measured_context_limit(&path).unwrap(), MAX_CONTEXT);
}

#[test]
fn a_file_over_the_budget_is_too_large_in_gigabytes() {
    let dir = tempfile::tempdir().unwrap();
    let path = model_file(dir.path(), &ShapeSpec::base(), 59_402_710_592);

    assert_eq!(
        measured_context_limit(&path).unwrap_err().to_string(),
        "this model is too large for Earshot Notes. The file is 59.4 GB, and the file and its \
         working memory must fit in 10.7 GB"
    );
}

#[test]
fn a_file_that_leaves_too_little_working_memory_is_too_large() {
    let dir = tempfile::tempdir().unwrap();
    let path = model_file(dir.path(), &ShapeSpec::base(), 10_200_000_000);

    assert_eq!(
        measured_context_limit(&path).unwrap_err().to_string(),
        "this model is too large for Earshot Notes. The file is 10.2 GB, and the file and its \
         working memory must fit in 10.7 GB"
    );
}

#[test]
fn a_model_with_a_short_context_reads_too_little_text() {
    let dir = tempfile::tempdir().unwrap();
    let spec = ShapeSpec::base().with_context(Some(2_048));
    let path = model_file(dir.path(), &spec, 1_000_000);

    assert_eq!(
        measured_context_limit(&path).unwrap_err().to_string(),
        "this model can read too little text at once to work with a meeting"
    );
}

#[test]
fn a_header_without_a_context_length_cannot_be_read() {
    let dir = tempfile::tempdir().unwrap();
    let spec = ShapeSpec::base().with_context(None);
    let path = model_file(dir.path(), &spec, 1_000_000);

    assert_eq!(
        measured_context_limit(&path).unwrap_err().to_string(),
        "Earshot Notes can't read this model file. It may be damaged or a kind that isn't supported"
    );
}

#[test]
fn the_logged_reason_is_one_short_line() {
    let architecture = format!("first\nsecond{}", "x".repeat(10_000));

    let reason = logged_reason(&GgufError::Missing(architecture));

    assert_eq!(reason.lines().count(), 1);
    assert_eq!(reason.chars().count(), 200);
    assert!(
        reason.starts_with("the GGUF header has no first\\nsecond"),
        "{reason}"
    );
}

#[test]
fn a_missing_file_is_named_as_missing_without_its_path() {
    let dir = tempfile::tempdir().unwrap();

    let message = measured_context_limit(&dir.path().join("private-name.gguf"))
        .unwrap_err()
        .to_string();

    assert!(
        message.starts_with("couldn't open the model file"),
        "{message}"
    );
    assert!(!message.contains("private-name"), "{message}");
}
