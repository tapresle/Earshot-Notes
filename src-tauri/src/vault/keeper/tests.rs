use std::os::unix::fs::PermissionsExt;

use super::testing::FakeKeeper;
use super::*;

fn key(byte: u8) -> DatabaseKey {
    DatabaseKey::from_bytes([byte; 32])
}

fn locked() -> KeySlot {
    KeySlot::Locked("earshot-locked-2026-12-26".into())
}

#[test]
fn a_key_file_gives_back_the_saved_key() {
    let dir = tempfile::tempdir().unwrap();
    let keeper = KeyFile::new(dir.path().to_path_buf());

    keeper.save(&KeySlot::Current, &key(1)).unwrap();

    assert_eq!(keeper.read(&KeySlot::Current).unwrap(), Some(key(1)));
}

#[test]
fn a_folder_without_a_key_file_has_no_key() {
    let dir = tempfile::tempdir().unwrap();

    assert_eq!(
        KeyFile::new(dir.path().to_path_buf())
            .read(&KeySlot::Current)
            .unwrap(),
        None
    );
}

#[test]
fn only_the_owner_can_read_a_key_file() {
    let dir = tempfile::tempdir().unwrap();
    let keeper = KeyFile::new(dir.path().to_path_buf());

    keeper.save(&KeySlot::Current, &key(1)).unwrap();

    let files: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap())
        .collect();
    assert_eq!(files.len(), 1);
    assert_eq!(
        files[0].metadata().unwrap().permissions().mode() & 0o777,
        0o600
    );
}

#[test]
fn a_damaged_key_file_is_an_error_and_not_a_missing_key() {
    let dir = tempfile::tempdir().unwrap();
    let keeper = KeyFile::new(dir.path().to_path_buf());
    keeper.save(&KeySlot::Current, &key(1)).unwrap();
    let file = std::fs::read_dir(dir.path())
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    std::fs::write(file.path(), "damaged").unwrap();

    assert!(keeper.read(&KeySlot::Current).is_err());
}

#[test]
fn the_key_of_a_locked_database_is_separate_from_the_current_key() {
    let dir = tempfile::tempdir().unwrap();
    let keeper = KeyFile::new(dir.path().to_path_buf());

    keeper.save(&KeySlot::Current, &key(1)).unwrap();
    keeper.save(&locked(), &key(2)).unwrap();
    keeper.delete(&locked()).unwrap();

    assert_eq!(keeper.read(&KeySlot::Current).unwrap(), Some(key(1)));
    assert_eq!(keeper.read(&locked()).unwrap(), None);
}

#[test]
fn deleting_a_key_that_is_not_there_succeeds() {
    let dir = tempfile::tempdir().unwrap();

    KeyFile::new(dir.path().to_path_buf())
        .delete(&locked())
        .unwrap();
}

#[test]
fn saving_checks_that_the_key_can_be_read_back() {
    let keeper = FakeKeeper::default();

    save_and_check(&keeper, &KeySlot::Current, &key(3)).unwrap();

    assert_eq!(keeper.read(&KeySlot::Current).unwrap(), Some(key(3)));
}

#[test]
fn a_key_that_does_not_read_back_is_not_saved() {
    let keeper = FakeKeeper::that_loses_keys();

    assert!(matches!(
        save_and_check(&keeper, &KeySlot::Current, &key(3)),
        Err(KeeperError::NotSaved)
    ));
}

#[test]
fn ai_apps_are_allowed_only_between_on_and_off() {
    let dir = tempfile::tempdir().unwrap();
    let keeper = KeyFile::new(dir.path().to_path_buf());
    assert!(!keeper.allows_ai_apps().unwrap());

    keeper.allow_ai_apps(true).unwrap();
    assert!(keeper.allows_ai_apps().unwrap());

    keeper.allow_ai_apps(false).unwrap();
    keeper.allow_ai_apps(false).unwrap();
    assert!(!keeper.allows_ai_apps().unwrap());
}
