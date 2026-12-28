use super::*;

fn record(id: &str, sha256: &str) -> ModelRecord {
    ModelRecord {
        id: id.into(),
        display_name: id.into(),
        file_path: format!("/models/{id}.gguf"),
        size_bytes: 100,
        sha256: sha256.into(),
        source: ModelSource::Import,
        source_url: None,
        version: Some("1".into()),
        min_runtime: Some("0.1.158".into()),
        added_at: 0,
    }
}

fn move_added_at_back(store: &Store, id: &str) {
    store
        .conn()
        .execute(
            "UPDATE models SET added_at = added_at - 1000 WHERE id = ?1",
            [id],
        )
        .unwrap();
}

#[test]
fn stores_and_finds_models_by_checksum() {
    let store = Store::open_in_memory().unwrap();
    let added = store.save_model(&record("a", "aaa")).unwrap();

    assert_eq!(store.model_by_sha256("aaa").unwrap(), Some(added));
    assert_eq!(store.model_by_sha256("zzz").unwrap(), None);
}

#[test]
fn rejects_a_duplicate_checksum() {
    let store = Store::open_in_memory().unwrap();
    store.save_model(&record("a", "same")).unwrap();

    assert!(store.save_model(&record("b", "same")).is_err());
}

#[test]
fn saving_a_model_again_replaces_its_record() {
    let store = Store::open_in_memory().unwrap();
    store
        .save_model_keeping_selection(&record("a", "old"))
        .unwrap();
    store
        .save_model_keeping_selection(&record("b", "other"))
        .unwrap();

    let saved = store
        .save_model_keeping_selection(&record("a", "new"))
        .unwrap();

    assert_eq!(store.list_models().unwrap().len(), 2);
    assert_eq!(store.model_by_sha256("old").unwrap(), None);
    assert_eq!(store.selected_model().unwrap(), Some(saved));
}

#[test]
fn uses_the_newest_model_until_one_is_selected() {
    let store = Store::open_in_memory().unwrap();
    assert_eq!(store.selected_model().unwrap(), None);
    store.save_model(&record("first", "1")).unwrap();
    move_added_at_back(&store, "first");
    store.save_model(&record("second", "2")).unwrap();

    assert_eq!(store.selected_model().unwrap().unwrap().id, "second");

    store.select_model("first").unwrap();
    assert_eq!(store.selected_model().unwrap().unwrap().id, "first");
}

#[test]
fn deleting_the_selected_model_falls_back_to_the_newest_remaining() {
    let store = Store::open_in_memory().unwrap();
    store.save_model(&record("first", "1")).unwrap();
    move_added_at_back(&store, "first");
    store.save_model(&record("second", "2")).unwrap();
    store.select_model("first").unwrap();

    store.delete_model("first").unwrap();

    assert_eq!(store.model_by_id("first").unwrap(), None);
    assert_eq!(store.selected_model().unwrap().unwrap().id, "second");
    assert_eq!(store.setting(SELECTED_MODEL).unwrap(), None);
}

#[test]
fn deleting_another_model_keeps_the_selection() {
    let store = Store::open_in_memory().unwrap();
    store.save_model(&record("first", "1")).unwrap();
    store.save_model(&record("second", "2")).unwrap();
    store.select_model("first").unwrap();

    store.delete_model("second").unwrap();

    assert_eq!(store.selected_model().unwrap().unwrap().id, "first");
}

#[test]
fn refuses_to_delete_an_unknown_model() {
    let store = Store::open_in_memory().unwrap();

    assert!(matches!(
        store.delete_model("ghost"),
        Err(StoreError::ModelNotFound(_))
    ));
}

#[test]
fn adding_a_model_selects_it_only_when_it_is_the_first() {
    let store = Store::open_in_memory().unwrap();

    let first = store
        .save_model_keeping_selection(&record("first", "1"))
        .unwrap();
    move_added_at_back(&store, "first");
    store
        .save_model_keeping_selection(&record("second", "2"))
        .unwrap();

    assert_eq!(store.selected_model().unwrap().unwrap().id, first.id);
}

#[test]
fn refuses_to_select_an_unknown_model() {
    let store = Store::open_in_memory().unwrap();

    assert!(matches!(
        store.select_model("ghost"),
        Err(StoreError::ModelNotFound(_))
    ));
}
