use super::*;

fn install_whisper(dir: &Path) {
    std::fs::write(whisper_path(dir), b"verified weights").unwrap();
}

#[test]
fn defaults_to_whistle() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();

    assert_eq!(selected_id(&store, dir.path()).unwrap(), WHISTLE_ID);
    assert_eq!(
        selected_engine(&store, dir.path()).unwrap(),
        Engine::Whistle
    );
}

#[test]
fn selects_whisper_once_downloaded() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    install_whisper(dir.path());

    select(&store, dir.path(), WHISPER_TURBO.id).unwrap();

    assert_eq!(
        selected_engine(&store, dir.path()).unwrap(),
        Engine::Whisper(Arc::new(whisper_path(dir.path())))
    );
}

#[test]
fn refuses_whisper_before_it_is_downloaded() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();

    let result = select(&store, dir.path(), WHISPER_TURBO.id);

    assert!(matches!(result, Err(SelectError::NotInstalled(_))));
    assert_eq!(selected_id(&store, dir.path()).unwrap(), WHISTLE_ID);
}

#[test]
fn refuses_an_unknown_model() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();

    assert!(matches!(
        select(&store, dir.path(), "../model.bin"),
        Err(SelectError::Unknown(_))
    ));
}

#[test]
fn falls_back_to_whistle_when_the_whisper_file_is_gone() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    install_whisper(dir.path());
    select(&store, dir.path(), WHISPER_TURBO.id).unwrap();

    std::fs::remove_file(whisper_path(dir.path())).unwrap();

    assert_eq!(
        selected_engine(&store, dir.path()).unwrap(),
        Engine::Whistle
    );
}

#[test]
fn removing_whisper_deletes_its_files_and_selects_whistle() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    install_whisper(dir.path());
    std::fs::write(partial_path(&whisper_path(dir.path())), b"part").unwrap();
    select(&store, dir.path(), WHISPER_TURBO.id).unwrap();

    remove_whisper(&store, dir.path()).unwrap();

    assert!(!whisper_installed(dir.path()));
    assert_eq!(whisper_partial_bytes(dir.path()), 0);
    assert_eq!(store.setting(TRANSCRIPTION_MODEL).unwrap(), None);
    remove_whisper(&store, dir.path()).unwrap();
}
