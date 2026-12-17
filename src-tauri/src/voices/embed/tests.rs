use super::*;

#[test]
fn reports_a_missing_model() {
    let dir = tempfile::tempdir().unwrap();
    let result = VoiceModel::load(&dir.path().join("missing.onnx"));
    assert!(matches!(result, Err(VoiceError::Model(_))));
}
