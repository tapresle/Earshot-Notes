use super::*;
use crate::models::KNOWN_MODELS;

fn known_file(dir: &Path, size: u64) -> PathBuf {
    let path = dir.join(KNOWN_MODELS[0].file_name);
    std::fs::create_dir_all(dir).unwrap();
    std::fs::File::create(&path).unwrap().set_len(size).unwrap();
    path
}

#[test]
fn a_downloaded_model_is_listed_again_in_a_new_database() {
    let dir = tempfile::tempdir().unwrap();
    let path = known_file(dir.path(), KNOWN_MODELS[0].size_bytes);
    let store = Store::open_in_memory().unwrap();

    register(&store, dir.path()).unwrap();

    let model = store.selected_model().unwrap().unwrap();
    assert_eq!(model.id, KNOWN_MODELS[0].id);
    assert_eq!(model.file_path, path.to_string_lossy());
}

#[test]
fn a_file_with_the_wrong_size_or_an_unknown_name_is_not_listed() {
    let dir = tempfile::tempdir().unwrap();
    known_file(dir.path(), 10);
    std::fs::write(dir.path().join("mine.gguf"), "imported").unwrap();
    let store = Store::open_in_memory().unwrap();

    register(&store, dir.path()).unwrap();

    assert!(store.list_models().unwrap().is_empty());
}

#[test]
fn listing_twice_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    known_file(dir.path(), KNOWN_MODELS[0].size_bytes);
    let store = Store::open_in_memory().unwrap();

    register(&store, dir.path()).unwrap();
    register(&store, dir.path()).unwrap();

    assert_eq!(store.list_models().unwrap().len(), 1);
}

#[test]
fn a_model_whose_folder_moved_is_found_again() {
    let dir = tempfile::tempdir().unwrap();
    let path = known_file(dir.path(), KNOWN_MODELS[0].size_bytes);
    let store = Store::open_in_memory().unwrap();
    register(&store, dir.path()).unwrap();
    let new_home = tempfile::tempdir().unwrap();
    let moved = new_home.path().join(KNOWN_MODELS[0].file_name);
    std::fs::rename(&path, &moved).unwrap();

    find_moved(&store, new_home.path()).unwrap();

    let model = store.selected_model().unwrap().unwrap();
    assert_eq!(model.file_path, moved.to_string_lossy());
}

#[test]
fn a_model_that_is_still_there_keeps_its_path() {
    let dir = tempfile::tempdir().unwrap();
    let path = known_file(dir.path(), KNOWN_MODELS[0].size_bytes);
    let store = Store::open_in_memory().unwrap();
    register(&store, dir.path()).unwrap();
    let other = tempfile::tempdir().unwrap();
    known_file(other.path(), KNOWN_MODELS[0].size_bytes);

    find_moved(&store, other.path()).unwrap();

    let model = store.selected_model().unwrap().unwrap();
    assert_eq!(model.file_path, path.to_string_lossy());
}

#[test]
fn copies_finished_downloads_and_leaves_the_originals() {
    let installed = tempfile::tempdir().unwrap();
    let own = tempfile::tempdir().unwrap();
    let original = known_file(installed.path(), KNOWN_MODELS[0].size_bytes);
    std::fs::write(installed.path().join("mine.gguf"), "imported").unwrap();
    std::fs::write(installed.path().join("other.gguf.part"), "half").unwrap();

    copy_downloads(installed.path(), own.path()).unwrap();

    assert!(original.exists());
    let copied: Vec<_> = std::fs::read_dir(own.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(copied, [KNOWN_MODELS[0].file_name]);
}

#[test]
fn a_mac_without_the_installed_app_has_nothing_to_copy() {
    let dir = tempfile::tempdir().unwrap();

    copy_downloads(&dir.path().join("missing"), &dir.path().join("own")).unwrap();
}
