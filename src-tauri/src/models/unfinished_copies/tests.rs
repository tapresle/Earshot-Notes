use std::os::unix::fs::PermissionsExt;

use super::*;
use crate::models::QWEN_3_5_4B;
use crate::store::ModelRecord;

fn file_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn models_folder_with(files: &[&str]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for file in files {
        std::fs::write(dir.path().join(file), "contents").unwrap();
    }
    dir
}

#[test]
fn deletes_the_copies_of_imports_and_of_copied_downloads() {
    let of_an_import = name("local-0123456789ab");
    let of_a_download = name(QWEN_3_5_4B.file_name);
    let dir = models_folder_with(&[&of_an_import, &of_a_download]);

    delete_all(dir.path(), &Store::open_in_memory().unwrap()).unwrap();

    assert_eq!(file_names(dir.path()), Vec::<String>::new());
}

#[test]
fn leaves_models_partial_downloads_and_other_files() {
    let others = [
        "copying",
        "model.gguf",
        "notes.copying.txt",
        "other.gguf.part",
    ];
    let dir = models_folder_with(&others);

    delete_all(dir.path(), &Store::open_in_memory().unwrap()).unwrap();

    assert_eq!(file_names(dir.path()), others);
}

#[test]
fn leaves_a_file_that_an_installed_model_uses() {
    let dir = models_folder_with(&["mine.copying", "unfinished.copying"]);
    let store = Store::open_in_memory().unwrap();
    store
        .save_model(&ModelRecord {
            file_path: dir.path().join("mine.copying").display().to_string(),
            ..QWEN_3_5_4B.record(dir.path())
        })
        .unwrap();

    delete_all(dir.path(), &store).unwrap();

    assert_eq!(file_names(dir.path()), ["mine.copying"]);
}

#[test]
fn leaves_folders_and_links_and_still_deletes_the_rest() {
    let elsewhere = models_folder_with(&["original"]);
    let dir = models_folder_with(&["unfinished.copying"]);
    std::fs::create_dir(dir.path().join("folder.copying")).unwrap();
    std::os::unix::fs::symlink(
        elsewhere.path().join("original"),
        dir.path().join("link.copying"),
    )
    .unwrap();

    delete_all(dir.path(), &Store::open_in_memory().unwrap()).unwrap();

    assert_eq!(file_names(dir.path()), ["folder.copying", "link.copying"]);
    assert_eq!(file_names(elsewhere.path()), ["original"]);
}

#[test]
fn a_missing_models_folder_has_nothing_to_delete() {
    let dir = tempfile::tempdir().unwrap();

    delete_all(
        &dir.path().join("missing"),
        &Store::open_in_memory().unwrap(),
    )
    .unwrap();
}

#[test]
fn a_copy_that_cannot_be_deleted_is_no_error() {
    let dir = models_folder_with(&["unfinished.copying"]);
    let read_only = std::fs::Permissions::from_mode(0o500);
    let writable = std::fs::metadata(dir.path()).unwrap().permissions();
    std::fs::set_permissions(dir.path(), read_only).unwrap();

    let result = delete_all(dir.path(), &Store::open_in_memory().unwrap());

    std::fs::set_permissions(dir.path(), writable).unwrap();
    result.unwrap();
    assert_eq!(file_names(dir.path()), ["unfinished.copying"]);
}
