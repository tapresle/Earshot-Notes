use super::*;
use crate::models::gguf::testing::{HeadCountKvSpec, ShapeSpec, header_bytes};
use crate::models::usable::UnusableModel;
use crate::store::encrypted;
use crate::vault::testing::key;
use std::time::{Duration, Instant};

fn fake_gguf(dir: &Path, name: &str, body: &[u8]) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, gguf_contents(body)).unwrap();
    path
}

fn gguf_contents(body: &[u8]) -> Vec<u8> {
    [header_bytes(&ShapeSpec::base()), body.to_vec()].concat()
}

fn known_file(source: &Path) -> KnownModel {
    KnownModel {
        sha256: Box::leak(sha256_file(source).unwrap().into_boxed_str()),
        ..QWEN_3_5_4B
    }
}

#[test]
fn imports_copies_and_selects_a_first_model() {
    let source_dir = tempfile::tempdir().unwrap();
    let models_dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let source = fake_gguf(source_dir.path(), "my-model.gguf", b"weights");

    let record = import(&source, models_dir.path(), &store, &[]).unwrap();

    assert_eq!(record.display_name, "my-model");
    assert_eq!(record.source, ModelSource::Import);
    assert_eq!(record.version, None);
    assert!(record.id.starts_with("local-"));
    assert_eq!(record.sha256, sha256_file(&source).unwrap());
    assert_eq!(
        std::fs::read(&record.file_path).unwrap(),
        std::fs::read(&source).unwrap()
    );
    assert_eq!(store.selected_model().unwrap(), Some(record));
}

#[test]
fn recognizes_a_known_model_by_checksum() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let source = fake_gguf(dir.path(), "downloaded.gguf", b"known");
    let sha256: &'static str = Box::leak(sha256_file(&source).unwrap().into_boxed_str());
    let known = KnownModel {
        sha256,
        ..QWEN_3_5_4B
    };

    let record = import(&source, &dir.path().join("models"), &store, &[known]).unwrap();

    assert_eq!(record.id, QWEN_3_5_4B.id);
    assert_eq!(record.display_name, "Qwen3.5 4B");
    assert!(record.file_path.ends_with(QWEN_3_5_4B.file_name));
    assert_eq!(record.version.as_deref(), Some(QWEN_3_5_4B.version));
    assert_eq!(record.min_runtime.as_deref(), Some("0.1.161"));
    assert_eq!(record.source_url, Some(QWEN_3_5_4B.url()));
}

#[test]
fn keeps_the_selected_model_when_importing_another() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = dir.path().join("models");
    let first = import(&fake_gguf(dir.path(), "a.gguf", b"a"), &models, &store, &[]).unwrap();

    import(&fake_gguf(dir.path(), "b.gguf", b"b"), &models, &store, &[]).unwrap();

    assert_eq!(store.selected_model().unwrap(), Some(first));
}

#[test]
fn reimporting_an_installed_model_does_not_select_it() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = dir.path().join("models");
    let a = fake_gguf(dir.path(), "a.gguf", b"a");
    import(&a, &models, &store, &[]).unwrap();
    let b = import(&fake_gguf(dir.path(), "b.gguf", b"b"), &models, &store, &[]).unwrap();
    store.select_model(&b.id).unwrap();

    import(&a, &models, &store, &[]).unwrap();

    assert_eq!(store.selected_model().unwrap(), Some(b));
}

#[test]
fn importing_the_same_file_twice_reuses_the_record() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let source = fake_gguf(dir.path(), "m.gguf", b"same");

    let first = import(&source, &dir.path().join("models"), &store, &[]).unwrap();
    let second = import(&source, &dir.path().join("models"), &store, &[]).unwrap();

    assert_eq!(first, second);
    assert_eq!(store.list_models().unwrap().len(), 1);
}

#[test]
fn keeps_both_files_when_names_collide() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = dir.path().join("models");
    let a = fake_gguf(dir.path(), "m.gguf", b"a");
    import(&a, &models, &store, &[]).unwrap();
    let other = tempfile::tempdir().unwrap();
    let b = fake_gguf(other.path(), "m.gguf", b"b");

    let second = import(&b, &models, &store, &[]).unwrap();

    assert!(
        second.file_path.ends_with("m-2.gguf"),
        "{}",
        second.file_path
    );
}

#[test]
fn importing_a_new_file_of_a_known_model_replaces_the_old_one() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = dir.path().join("models");
    let old_file = fake_gguf(dir.path(), "old.gguf", b"old");
    let old = import(&old_file, &models, &store, &[known_file(&old_file)]).unwrap();
    let other = fake_gguf(dir.path(), "other.gguf", b"other");
    import(&other, &models, &store, &[]).unwrap();
    let new_file = fake_gguf(dir.path(), "new.gguf", b"new weights");

    let new = import(&new_file, &models, &store, &[known_file(&new_file)]).unwrap();

    assert_eq!(new.file_path, old.file_path);
    assert_eq!(
        std::fs::read(&new.file_path).unwrap(),
        std::fs::read(&new_file).unwrap()
    );
    assert_eq!(new.size_bytes as u64, size_of(&new_file));
    assert_eq!(store.selected_model().unwrap(), Some(new));
    assert_eq!(std::fs::read_dir(&models).unwrap().count(), 2);
}

fn store_with_a_second_connection(dir: &Path) -> (Store, rusqlite::Connection) {
    let path = dir.join("test.db");
    let store = Store::open(&path, &key(1)).unwrap();
    let other = encrypted::connect_existing(&path, &key(1)).unwrap();
    (store, other)
}

const REFUSE_MODELS: &str = "CREATE TRIGGER refuse BEFORE INSERT ON models
     BEGIN SELECT RAISE(ABORT, 'refused'); END";

#[test]
fn an_import_that_cannot_be_saved_leaves_no_new_file() {
    let dir = tempfile::tempdir().unwrap();
    let models = dir.path().join("models");
    let (store, database) = store_with_a_second_connection(dir.path());
    database.execute_batch(REFUSE_MODELS).unwrap();
    let source = fake_gguf(dir.path(), "m.gguf", b"weights");

    assert!(import(&source, &models, &store, &[]).is_err());

    assert_eq!(std::fs::read_dir(&models).unwrap().count(), 0);
}

#[test]
fn an_import_that_cannot_get_its_name_leaves_no_unfinished_copy() {
    let dir = tempfile::tempdir().unwrap();
    let models = dir.path().join("models");
    let store = Store::open_in_memory().unwrap();
    let old_file = fake_gguf(dir.path(), "old.gguf", b"old");
    let old = import(&old_file, &models, &store, &[known_file(&old_file)]).unwrap();
    std::fs::remove_file(&old.file_path).unwrap();
    std::fs::create_dir(&old.file_path).unwrap();
    let new_file = fake_gguf(dir.path(), "new.gguf", b"new");

    let result = import(&new_file, &models, &store, &[known_file(&new_file)]);

    assert!(matches!(result, Err(ImportError::Io(_))), "{result:?}");
    assert!(!copying_path(QWEN_3_5_4B.id, &models).exists());
}

#[test]
fn a_replacement_that_cannot_be_saved_keeps_a_usable_file() {
    let dir = tempfile::tempdir().unwrap();
    let models = dir.path().join("models");
    let (store, database) = store_with_a_second_connection(dir.path());
    let old_file = fake_gguf(dir.path(), "old.gguf", b"old");
    let old = import(&old_file, &models, &store, &[known_file(&old_file)]).unwrap();
    database.execute_batch(REFUSE_MODELS).unwrap();
    let new_file = fake_gguf(dir.path(), "new.gguf", b"new");

    assert!(import(&new_file, &models, &store, &[known_file(&new_file)]).is_err());

    assert!(Path::new(&old.file_path).exists());
    assert_eq!(store.selected_model().unwrap(), Some(old));
}

#[test]
fn a_job_that_reads_the_old_file_keeps_its_contents() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = dir.path().join("models");
    let old_file = fake_gguf(dir.path(), "old.gguf", b"old");
    let old = import(&old_file, &models, &store, &[known_file(&old_file)]).unwrap();
    let mut in_use = File::open(&old.file_path).unwrap();
    let new_file = fake_gguf(dir.path(), "new.gguf", b"new");

    import(&new_file, &models, &store, &[known_file(&new_file)]).unwrap();

    let mut contents = Vec::new();
    in_use.read_to_end(&mut contents).unwrap();
    assert_eq!(contents, gguf_contents(b"old"));
}

#[test]
fn a_replacement_that_cannot_be_copied_leaves_the_old_model() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = dir.path().join("models");
    let old_file = fake_gguf(dir.path(), "old.gguf", b"old");
    let old = import(&old_file, &models, &store, &[known_file(&old_file)]).unwrap();
    std::fs::create_dir(copying_path(QWEN_3_5_4B.id, &models)).unwrap();
    let new_file = fake_gguf(dir.path(), "new.gguf", b"new");

    let result = import(&new_file, &models, &store, &[known_file(&new_file)]);

    assert!(matches!(result, Err(ImportError::Io(_))), "{result:?}");
    assert_eq!(
        std::fs::read(&old.file_path).unwrap(),
        gguf_contents(b"old")
    );
    assert_eq!(store.selected_model().unwrap(), Some(old));
}

#[test]
fn a_new_file_never_replaces_one_outside_the_models_folder() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = dir.path().join("models");
    let outside = fake_gguf(dir.path(), "outside.gguf", b"old");
    store
        .save_model(&known_file(&outside).record(&outside))
        .unwrap();
    let new_file = fake_gguf(dir.path(), "new.gguf", b"new");

    let new = import(&new_file, &models, &store, &[known_file(&new_file)]).unwrap();

    assert_eq!(std::fs::read(&outside).unwrap(), gguf_contents(b"old"));
    assert!(Path::new(&new.file_path).starts_with(&models));
}

#[test]
fn an_import_keeps_a_model_that_was_saved_while_it_copied() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = dir.path().join("models");
    std::fs::create_dir(&models).unwrap();
    let source = fake_gguf(dir.path(), "m.gguf", b"imported");
    let sha256 = sha256_file(&source).unwrap();
    let copying = copying_path(&local_id(&sha256), &models);
    let downloaded = models.join("m.gguf");

    let imported = std::thread::scope(|scope| {
        let saving = file_place::save_alone();
        let import = scope.spawn(|| copy_and_save(&source, sha256, &models, &store, &[]).unwrap());
        let started = Instant::now();
        while !copying.exists() {
            assert!(
                started.elapsed() < Duration::from_secs(10),
                "no copy started"
            );
            std::thread::yield_now();
        }
        std::thread::sleep(Duration::from_millis(50));
        assert!(copying.exists(), "the import did not wait for its turn");
        std::fs::write(&downloaded, b"downloaded").unwrap();
        store
            .save_model(&known_file(&downloaded).record(&downloaded))
            .unwrap();
        drop(saving);
        import.join().unwrap()
    });

    assert_eq!(std::fs::read(&downloaded).unwrap(), b"downloaded");
    assert!(imported.file_path.ends_with("m-2.gguf"));
}

fn import_both_at_once(
    first: &Path,
    second: &Path,
    models: &Path,
    store: &Store,
) -> [Result<ModelRecord, ImportError>; 2] {
    std::thread::scope(|scope| {
        let saving = file_place::save_alone();
        let imports =
            [first, second].map(|source| scope.spawn(|| import(source, models, store, &[])));
        std::thread::sleep(Duration::from_millis(100));
        drop(saving);
        imports.map(|import| import.join().unwrap())
    })
}

fn file_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn two_imports_of_one_file_at_once_give_the_same_model() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = dir.path().join("models");
    let source = fake_gguf(dir.path(), "m.gguf", b"weights");

    let [first, second] = import_both_at_once(&source, &source, &models, &store);

    let model = first.unwrap();
    assert_eq!(second.unwrap(), model);
    assert_eq!(store.list_models().unwrap(), vec![model]);
    assert_eq!(file_names(&models), ["m.gguf"]);
    assert_eq!(
        std::fs::read(models.join("m.gguf")).unwrap(),
        std::fs::read(&source).unwrap()
    );
}

#[test]
fn imports_of_two_files_at_once_both_finish() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = dir.path().join("models");
    let one = fake_gguf(dir.path(), "one.gguf", b"one");
    let two = fake_gguf(dir.path(), "two.gguf", b"two");

    let imports = import_both_at_once(&one, &two, &models, &store);

    for import in imports {
        import.unwrap();
    }
    assert_eq!(store.list_models().unwrap().len(), 2);
    assert_eq!(file_names(&models), ["one.gguf", "two.gguf"]);
}

#[test]
fn an_import_works_after_another_import_failed() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = dir.path().join("models");
    let source = fake_gguf(dir.path(), "m.gguf", b"weights");
    std::fs::write(&models, "a file blocks the models folder").unwrap();
    assert!(matches!(
        import(&source, &models, &store, &[]),
        Err(ImportError::Io(_))
    ));
    std::fs::remove_file(&models).unwrap();

    let model = import(&source, &models, &store, &[]).unwrap();

    assert_eq!(store.list_models().unwrap(), vec![model]);
}

fn models_folder_with_an_unlisted_file(
    contents: &[u8],
) -> (tempfile::TempDir, PathBuf, KnownModel) {
    let dir = tempfile::tempdir().unwrap();
    let source = fake_gguf(dir.path(), "copy.gguf", b"weights");
    let known = KnownModel {
        size_bytes: std::fs::metadata(&source).unwrap().len(),
        ..known_file(&source)
    };
    std::fs::create_dir(dir.path().join("models")).unwrap();
    std::fs::write(dir.path().join("models").join(known.file_name), contents).unwrap();
    (dir, source, known)
}

#[test]
fn an_import_uses_the_same_file_that_is_in_the_models_folder() {
    let (dir, source, known) = models_folder_with_an_unlisted_file(&gguf_contents(b"weights"));
    let store = Store::open_in_memory().unwrap();
    let models = dir.path().join("models");

    let model = import(&source, &models, &store, std::slice::from_ref(&known)).unwrap();

    assert_eq!(Path::new(&model.file_path), models.join(known.file_name));
    assert_eq!(file_names(&models), [known.file_name]);
    assert_eq!(store.list_models().unwrap(), vec![model]);
}

#[test]
fn an_import_uses_a_model_that_the_check_listed_first() {
    let (dir, source, known) = models_folder_with_an_unlisted_file(&gguf_contents(b"weights"));
    let store = Store::open_in_memory().unwrap();
    let models = dir.path().join("models");

    let (listed, imported) = std::thread::scope(|scope| {
        let saving = file_place::save_alone();
        let import =
            scope.spawn(|| import(&source, &models, &store, std::slice::from_ref(&known)).unwrap());
        std::thread::sleep(Duration::from_millis(500));
        let listed = store
            .save_model(&known.record(&models.join(known.file_name)))
            .unwrap();
        drop(saving);
        (listed, import.join().unwrap())
    });

    assert_eq!(imported, listed);
    assert_eq!(store.list_models().unwrap(), vec![listed]);
}

#[test]
fn an_import_copies_when_the_file_in_the_models_folder_has_other_contents() {
    let (dir, source, known) = models_folder_with_an_unlisted_file(&gguf_contents(b"garbage"));
    let store = Store::open_in_memory().unwrap();
    let models = dir.path().join("models");

    let model = import(&source, &models, &store, std::slice::from_ref(&known)).unwrap();

    assert_eq!(
        std::fs::read(&model.file_path).unwrap(),
        gguf_contents(b"weights")
    );
    assert_eq!(
        std::fs::read(models.join(known.file_name)).unwrap(),
        gguf_contents(b"garbage")
    );
}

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
fn rejects_a_file_that_is_not_gguf() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let source = dir.path().join("notes.txt");
    std::fs::write(&source, b"hello").unwrap();

    assert!(matches!(
        import(&source, dir.path(), &store, &[]),
        Err(ImportError::NotAModel)
    ));
    assert!(store.list_models().unwrap().is_empty());
}

fn model_with_a_short_context(dir: &Path) -> PathBuf {
    let path = dir.join("short.gguf");
    let spec = ShapeSpec::base().with_context(Some(2_048));
    std::fs::write(&path, header_bytes(&spec)).unwrap();
    path
}

fn size_of(path: &Path) -> u64 {
    std::fs::metadata(path).unwrap().len()
}

#[test]
fn a_model_that_is_too_large_is_refused_without_reading_it_all() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = dir.path().join("models");
    let source = fake_gguf(dir.path(), "huge.gguf", b"");
    File::options()
        .write(true)
        .open(&source)
        .unwrap()
        .set_len(59_402_710_592)
        .unwrap();
    let started = Instant::now();

    let error = import(&source, &models, &store, KNOWN_MODELS).unwrap_err();

    assert!(matches!(
        error,
        ImportError::Unusable(UnusableModel::TooLarge { .. })
    ));
    assert!(started.elapsed() < Duration::from_secs(5));
    assert!(!models.exists());
    assert_eq!(store.list_models().unwrap(), vec![]);
}

#[test]
fn a_model_with_a_short_context_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = dir.path().join("models");
    let source = model_with_a_short_context(dir.path());

    let error = import(&source, &models, &store, KNOWN_MODELS).unwrap_err();

    assert!(matches!(
        error,
        ImportError::Unusable(UnusableModel::ShortContext)
    ));
    assert!(!models.exists());
    assert_eq!(store.list_models().unwrap(), vec![]);
}

#[test]
fn a_model_with_a_damaged_header_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = dir.path().join("models");
    let source = dir.path().join("damaged.gguf");
    std::fs::write(&source, b"GGUF and then nothing useful").unwrap();

    let error = import(&source, &models, &store, KNOWN_MODELS).unwrap_err();

    assert!(matches!(
        error,
        ImportError::Unusable(UnusableModel::Unreadable)
    ));
    assert!(!models.exists());
    assert_eq!(store.list_models().unwrap(), vec![]);
}

#[test]
fn a_known_model_is_never_refused_for_its_header() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let source = model_with_a_short_context(dir.path());
    let known = KnownModel {
        size_bytes: size_of(&source),
        ..known_file(&source)
    };

    let model = import(&source, &dir.path().join("models"), &store, &[known]).unwrap();

    assert_eq!(model.id, QWEN_3_5_4B.id);
    assert_eq!(store.list_models().unwrap(), vec![model]);
}

#[test]
fn a_file_with_only_the_size_of_a_known_model_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = dir.path().join("models");
    let source = model_with_a_short_context(dir.path());
    let known = KnownModel {
        size_bytes: size_of(&source),
        ..QWEN_3_5_4B
    };

    let error = import(&source, &models, &store, &[known]).unwrap_err();

    assert!(matches!(
        error,
        ImportError::Unusable(UnusableModel::ShortContext)
    ));
    assert!(!models.exists());
    assert_eq!(store.list_models().unwrap(), vec![]);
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
