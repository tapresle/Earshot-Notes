use super::*;

#[test]
fn counts_the_model_as_installed_only_when_its_file_is_in_place() {
    let dir = tempfile::tempdir().unwrap();
    assert!(!voice_model_installed(dir.path()));
    std::fs::write(partial_path(&voice_model_path(dir.path())), [0; 10]).unwrap();
    assert!(!voice_model_installed(dir.path()));
    assert_eq!(voice_model_partial_bytes(dir.path()), 10);
    std::fs::write(voice_model_path(dir.path()), [0; 4]).unwrap();
    assert!(voice_model_installed(dir.path()));
}
