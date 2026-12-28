use super::*;
use crate::models::QWEN_3_5_4B;
use std::time::Duration;

const CONTENTS: &[u8] = b"the contents of the known model";

fn known_model() -> KnownModel {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("f");
    std::fs::write(&path, CONTENTS).unwrap();
    KnownModel {
        file_name: "small.gguf",
        sha256: Box::leak(sha256_file(&path).unwrap().into_boxed_str()),
        size_bytes: CONTENTS.len() as u64,
        ..QWEN_3_5_4B
    }
}

#[test]
fn a_file_with_the_right_contents_is_listed() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    std::fs::write(dir.path().join("small.gguf"), CONTENTS).unwrap();

    let listed = check(&known_model(), &store, dir.path()).unwrap().unwrap();

    assert_eq!(store.list_models().unwrap(), vec![listed]);
}

#[test]
fn a_file_that_cannot_be_read_is_not_listed() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();

    let listed = check(&known_model(), &store, dir.path()).unwrap();

    assert_eq!(listed, None);
    assert_eq!(store.list_models().unwrap(), vec![]);
}

#[test]
fn a_model_that_was_installed_during_the_check_keeps_its_record() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let model = known_model();
    let imported = dir.path().join("small-2.gguf");
    std::fs::write(dir.path().join("small.gguf"), CONTENTS).unwrap();
    std::fs::write(&imported, CONTENTS).unwrap();

    let installed = std::thread::scope(|scope| {
        let saving = file_place::save_alone();
        let check = scope.spawn(|| check(&model, &store, dir.path()).unwrap());
        std::thread::sleep(Duration::from_millis(100));
        let installed = store.save_model(&model.record(&imported)).unwrap();
        drop(saving);
        assert_eq!(check.join().unwrap(), None);
        installed
    });

    assert_eq!(store.list_models().unwrap(), vec![installed]);
}
