use super::*;
use crate::models::download::DownloadError;
use crate::models::{KNOWN_MODELS, file_place, sha256_file};
use std::sync::Mutex;
use std::time::Duration;

fn known_file(dir: &Path, size: u64) -> PathBuf {
    let path = dir.join(KNOWN_MODELS[0].file_name);
    std::fs::create_dir_all(dir).unwrap();
    std::fs::File::create(&path).unwrap().set_len(size).unwrap();
    path
}

const CONTENTS: &[u8] = b"the contents of the known model";

fn small_model(id: &'static str, file_name: &'static str, contents: &[u8]) -> KnownModel {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("f");
    std::fs::write(&path, contents).unwrap();
    KnownModel {
        id,
        file_name,
        sha256: Box::leak(sha256_file(&path).unwrap().into_boxed_str()),
        size_bytes: contents.len() as u64,
        ..KNOWN_MODELS[0]
    }
}

fn known(models: impl Into<Vec<KnownModel>>) -> &'static [KnownModel] {
    Box::leak(models.into().into_boxed_slice())
}

struct Found {
    dir: tempfile::TempDir,
    store: Arc<Store>,
    known: &'static [KnownModel],
    downloads: Downloads,
}

impl Found {
    fn new(known: &'static [KnownModel]) -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
            store: Arc::new(Store::open_in_memory().unwrap()),
            known,
            downloads: Downloads::default(),
        }
    }

    fn one_model() -> Self {
        Self::new(known([small_model("small", "small.gguf", CONTENTS)]))
    }

    fn write(&self, name: &str, contents: &[u8]) -> PathBuf {
        let path = self.dir.path().join(name);
        std::fs::write(&path, contents).unwrap();
        path
    }

    fn list(&self) -> Vec<DownloadEvent<ModelRecord>> {
        let events = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&events);
        list_found(
            self.known,
            &self.store,
            self.dir.path(),
            &self.downloads,
            Arc::new(move |event| seen.lock().unwrap().push(event)),
        )
        .unwrap();
        let events = events.lock().unwrap();
        events.clone()
    }
}

fn verifying(id: &str) -> DownloadEvent<ModelRecord> {
    DownloadEvent::Progress {
        model_id: id.into(),
        phase: Phase::Verifying,
    }
}

#[test]
fn a_downloaded_model_is_listed_again_in_a_new_database() {
    let found = Found::one_model();
    let path = found.write("small.gguf", CONTENTS);

    let events = found.list();

    let model = found.store.selected_model().unwrap().unwrap();
    assert_eq!(model.id, "small");
    assert_eq!(model.file_path, path.to_string_lossy());
    assert_eq!(model.sha256, sha256_file(&path).unwrap());
    assert_eq!(events, [verifying("small"), DownloadEvent::Done(model)]);
    assert_eq!(found.downloads.status(), None);
}

#[test]
fn a_file_with_other_contents_is_not_listed_and_stays() {
    let found = Found::one_model();
    let other = vec![b'x'; CONTENTS.len()];
    let path = found.write("small.gguf", &other);

    let events = found.list();

    assert_eq!(found.store.list_models().unwrap(), vec![]);
    assert_eq!(std::fs::read(&path).unwrap(), other);
    assert!(matches!(
        events.as_slice(),
        [
            DownloadEvent::Progress { .. },
            DownloadEvent::Failed {
                cancelled: true,
                ..
            }
        ]
    ));
}

#[test]
fn a_file_that_cannot_be_read_is_not_listed() {
    let found = Found::one_model();

    let listed = check(&found.known[0], &found.store, found.dir.path()).unwrap();

    assert_eq!(listed, None);
    assert_eq!(found.store.list_models().unwrap(), vec![]);
}

#[test]
fn a_wrong_file_does_not_stop_the_check_of_the_next_one() {
    let found = Found::new(known([
        small_model("wrong", "wrong.gguf", CONTENTS),
        small_model("right", "right.gguf", CONTENTS),
    ]));
    found.write("wrong.gguf", &vec![b'x'; CONTENTS.len()]);
    found.write("right.gguf", CONTENTS);

    found.list();

    let ids: Vec<_> = found
        .store
        .list_models()
        .unwrap()
        .into_iter()
        .map(|model| model.id)
        .collect();
    assert_eq!(ids, ["right"]);
}

#[test]
fn a_file_with_the_wrong_size_or_an_unknown_name_is_not_checked() {
    let found = Found::one_model();
    found.write("small.gguf", b"half");
    found.write("mine.gguf", CONTENTS);

    assert_eq!(found.list(), []);
    assert_eq!(found.store.list_models().unwrap(), vec![]);
}

#[test]
fn a_listed_model_is_not_checked_again() {
    let found = Found::one_model();
    found.write("small.gguf", CONTENTS);
    found.list();

    assert_eq!(found.list(), []);
    assert_eq!(found.store.list_models().unwrap().len(), 1);
}

#[test]
fn a_file_that_another_model_uses_is_not_checked() {
    let found = Found::one_model();
    let path = found.write("Small.gguf", CONTENTS);
    let imported = found
        .store
        .save_model(&ModelRecord {
            id: "local-1".into(),
            sha256: "1".repeat(64),
            ..found.known[0].record(&path)
        })
        .unwrap();

    assert_eq!(found.list(), []);
    assert_eq!(found.store.list_models().unwrap(), vec![imported]);
}

#[test]
fn an_installed_older_file_of_the_model_keeps_its_record() {
    let found = Found::one_model();
    let older = found.write("small-2.gguf", b"older");
    found.write("small.gguf", CONTENTS);
    let installed = found
        .store
        .save_model(&ModelRecord {
            sha256: "0".repeat(64),
            ..found.known[0].record(&older)
        })
        .unwrap();

    assert_eq!(found.list(), []);
    assert_eq!(found.store.list_models().unwrap(), vec![installed]);
}

#[test]
fn a_model_that_was_installed_during_the_check_keeps_its_record() {
    let found = Found::one_model();
    let model = &found.known[0];
    let checked = found.write("small.gguf", CONTENTS);
    let imported = found.write("small-2.gguf", CONTENTS);

    let saving = file_place::save_alone();
    let installed = std::thread::scope(|scope| {
        let check = scope.spawn(|| check(model, &found.store, found.dir.path()).unwrap());
        std::thread::sleep(Duration::from_millis(100));
        let installed = found.store.save_model(&model.record(&imported)).unwrap();
        drop(saving);
        assert_eq!(check.join().unwrap(), None);
        installed
    });

    assert!(checked.exists());
    assert_eq!(found.store.list_models().unwrap(), vec![installed]);
}

#[test]
fn a_running_download_keeps_its_place() {
    let found = Found::one_model();
    found.write("small.gguf", CONTENTS);
    let (finish, finished) = mpsc::channel::<()>();
    found
        .downloads
        .start(
            &found.known[0],
            Box::new(move |_, _| {
                let _ = finished.recv();
                Err::<ModelRecord, _>(DownloadError::Cancelled)
            }),
            Arc::new(|_| {}),
        )
        .unwrap();

    assert_eq!(found.list(), []);

    assert!(found.downloads.status().is_some());
    assert_eq!(found.store.list_models().unwrap(), vec![]);
    drop(finish);
}

#[test]
fn a_model_whose_folder_moved_is_found_again() {
    let dir = tempfile::tempdir().unwrap();
    let path = known_file(dir.path(), KNOWN_MODELS[0].size_bytes);
    let store = Store::open_in_memory().unwrap();
    store.save_model(&KNOWN_MODELS[0].record(&path)).unwrap();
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
    store.save_model(&KNOWN_MODELS[0].record(&path)).unwrap();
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
