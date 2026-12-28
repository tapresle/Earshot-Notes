use std::cell::Cell;
use std::sync::Arc;

use super::*;
use crate::vault::database_file::DatabaseFile;
use crate::vault::keeper::KeyKeeper;
use crate::vault::keeper::testing::FakeKeeper;
use crate::vault::testing::{SECRET, encrypted_database, key, unencrypted_database};

const DATE: &str = "2026-12-26";

struct Mac {
    _dir: tempfile::TempDir,
    place: Place,
    keeper: Arc<FakeKeeper>,
}

fn mac(keeper: FakeKeeper) -> Mac {
    let dir = tempfile::tempdir().unwrap();
    let keeper = Arc::new(keeper);
    Mac {
        place: Place {
            dir: dir.path().join("data"),
            keeper: keeper.clone(),
            installed_models: None,
        },
        _dir: dir,
        keeper,
    }
}

impl Mac {
    fn database(&self) -> std::path::PathBuf {
        std::fs::create_dir_all(&self.place.dir).unwrap();
        self.place.dir.join(DATABASE_FILE)
    }

    fn open(&self) -> Result<Store, OpenError> {
        open(&self.place, &|| {})
    }

    fn saved_key(&self) -> Option<DatabaseKey> {
        self.keeper.read(&KeySlot::Current).unwrap()
    }
}

fn meetings(store: &Store) -> usize {
    store.list_meetings(None, 50).unwrap().meetings.len()
}

#[test]
fn a_new_install_makes_a_key_and_an_encrypted_database() {
    let mac = mac(FakeKeeper::default());

    let store = mac.open().unwrap();
    store.create_meeting("Kickoff").unwrap();
    drop(store);

    assert!(mac.saved_key().is_some());
    assert_eq!(
        DatabaseFile::read(&mac.database()).unwrap(),
        DatabaseFile::Encrypted
    );
    assert_eq!(meetings(&mac.open().unwrap()), 1);
}

#[test]
fn a_new_install_makes_no_database_when_its_key_cannot_be_saved() {
    let mac = mac(FakeKeeper::that_loses_keys());

    assert!(matches!(mac.open(), Err(OpenError::Key(_))));

    assert!(!mac.database().exists());
}

#[test]
fn an_update_encrypts_the_database_of_the_older_version() {
    let mac = mac(FakeKeeper::default());
    drop(unencrypted_database(&mac.database()));
    let told = Cell::new(0);

    let store = open(&mac.place, &|| told.set(told.get() + 1)).unwrap();

    assert_eq!(meetings(&store), 5);
    assert_eq!(told.get(), 1);
    assert_eq!(
        DatabaseFile::read(&mac.database()).unwrap(),
        DatabaseFile::Encrypted
    );
}

#[test]
fn an_update_changes_nothing_when_the_key_cannot_be_saved() {
    let mac = mac(FakeKeeper::that_loses_keys());
    drop(unencrypted_database(&mac.database()));

    assert!(matches!(mac.open(), Err(OpenError::Key(_))));

    assert_eq!(
        DatabaseFile::read(&mac.database()).unwrap(),
        DatabaseFile::Unencrypted
    );
}

#[test]
fn an_encrypted_database_without_a_key_is_locked_and_stays() {
    let mac = mac(FakeKeeper::default());
    encrypted_database(&mac.database(), &key(1));
    let before = std::fs::read(mac.database()).unwrap();

    assert!(matches!(
        mac.open(),
        Err(OpenError::Locked(LockedReason::NoKey))
    ));

    assert_eq!(std::fs::read(mac.database()).unwrap(), before);
    assert_eq!(mac.saved_key(), None);
}

#[test]
fn a_database_from_another_mac_is_locked_when_this_mac_has_its_own_key() {
    let mac = mac(FakeKeeper::holding(key(2)));
    encrypted_database(&mac.database(), &key(1));

    assert!(matches!(
        mac.open(),
        Err(OpenError::Locked(LockedReason::KeyDoesNotOpen))
    ));

    assert_eq!(mac.saved_key(), Some(key(2)));
}

#[test]
fn a_temporary_keychain_error_makes_no_database_and_a_later_try_opens_it() {
    let mac = mac(FakeKeeper::holding(key(1)));
    mac.keeper.fail_with(Some(-25308));
    std::fs::create_dir_all(&mac.place.dir).unwrap();

    assert!(matches!(mac.open(), Err(OpenError::Key(_))));
    assert!(!mac.place.dir.join(DATABASE_FILE).exists());

    encrypted_database(&mac.database(), &key(1));
    assert!(matches!(mac.open(), Err(OpenError::Key(_))));
    mac.keeper.fail_with(None);
    assert_eq!(meetings(&mac.open().unwrap()), 5);
}

#[test]
fn the_recovery_key_opens_a_locked_database_and_is_saved() {
    for keeper in [FakeKeeper::default(), FakeKeeper::holding(key(2))] {
        let mac = mac(keeper);
        encrypted_database(&mac.database(), &key(1));

        unlock(&mac.place, &key(1).recovery_key()).unwrap();

        assert_eq!(mac.saved_key(), Some(key(1)));
        assert_eq!(meetings(&mac.open().unwrap()), 5);
    }
}

#[test]
fn a_wrong_recovery_key_changes_nothing_and_says_what_is_wrong() {
    let mac = mac(FakeKeeper::holding(key(2)));
    encrypted_database(&mac.database(), &key(1));

    let typed_wrong = key(1).recovery_key().replace('-', "").replacen('0', "1", 1);
    assert!(matches!(
        unlock(&mac.place, &typed_wrong),
        Err(UnlockError::RecoveryKey(RecoveryKeyError::Mistyped))
    ));
    assert!(matches!(
        unlock(&mac.place, &key(3).recovery_key()),
        Err(UnlockError::OtherDatabase)
    ));

    assert_eq!(mac.saved_key(), Some(key(2)));
    assert!(matches!(mac.open(), Err(OpenError::Locked(_))));
}

#[test]
fn continuing_without_the_meetings_starts_empty_with_a_new_key() {
    let mac = mac(FakeKeeper::holding(key(2)));
    encrypted_database(&mac.database(), &key(1));

    continue_without_meetings(&mac.place, DATE).unwrap();

    let store = mac.open().unwrap();
    assert_eq!(meetings(&store), 0);
    assert!(![Some(key(1)), Some(key(2)), None].contains(&mac.saved_key()));
    let locked = mac.place.dir.join("earshot-locked-2026-12-26/earshot.db");
    assert!(Store::open(&locked, &key(1)).is_ok());
}

#[test]
fn a_database_that_opens_is_never_set_aside() {
    let mac = mac(FakeKeeper::holding(key(1)));
    encrypted_database(&mac.database(), &key(1));

    assert!(matches!(
        continue_without_meetings(&mac.place, DATE),
        Err(ContinueError::NotLocked)
    ));

    assert_eq!(meetings(&mac.open().unwrap()), 5);
}

#[test]
fn a_keychain_error_never_sets_a_database_aside() {
    let mac = mac(FakeKeeper::holding(key(1)));
    encrypted_database(&mac.database(), &key(1));
    mac.keeper.fail_with(Some(-25308));

    assert!(matches!(
        continue_without_meetings(&mac.place, DATE),
        Err(ContinueError::Key(KeeperError::Keychain(-25308)))
    ));

    assert!(mac.place.dir.join(DATABASE_FILE).exists());
}

#[test]
fn searching_works_after_an_update() {
    let mac = mac(FakeKeeper::default());
    drop(unencrypted_database(&mac.database()));

    let found = mac
        .open()
        .unwrap()
        .search_meetings(SECRET, None, 10)
        .unwrap();

    assert_eq!(found.meetings.len(), 5);
}

#[test]
fn opening_finishes_a_restore_that_a_quit_interrupted() {
    let mac = mac(FakeKeeper::default());
    let folder = mac.database().with_file_name("earshot-locked-2026-12-26");
    std::fs::create_dir_all(folder.join("recordings/4")).unwrap();
    std::fs::write(folder.join("recordings/4/0-me.wav"), "old audio").unwrap();
    let old = folder.join(DATABASE_FILE);
    encrypted_database(&old, &key(1));
    let store = mac.open().unwrap();
    store
        .merge(&old, &key(1), "earshot-locked-2026-12-26")
        .unwrap();
    drop(store);

    let store = mac.open().unwrap();

    assert_eq!(meetings(&store), 5);
    assert!(mac.place.dir.join("recordings/4/0-me.wav").exists());
    assert!(!folder.exists());
    assert!(store.unfinished_restores().unwrap().is_empty());
}

fn mac_with_a_move_that_failed_partway() -> Mac {
    let mac = mac(FakeKeeper::holding(key(2)));
    encrypted_database(&mac.database(), &key(1));
    mac.keeper.fail_deletes(true);
    assert!(matches!(
        continue_without_meetings(&mac.place, DATE),
        Err(ContinueError::SetAside(_))
    ));
    mac.keeper.fail_deletes(false);
    mac
}

#[test]
fn a_recovery_key_after_a_failed_move_never_replaces_the_old_meetings() {
    let mac = mac_with_a_move_that_failed_partway();

    assert!(unlock(&mac.place, &key(1).recovery_key()).is_err());
    assert!(!mac.database().exists());

    assert_eq!(meetings(&mac.open().unwrap()), 0);
    let locked = mac.place.dir.join("earshot-locked-2026-12-26/earshot.db");
    assert_eq!(meetings(&Store::open(&locked, &key(1)).unwrap()), 5);
}

#[test]
fn a_check_for_locked_meetings_makes_no_database() {
    let mac = mac_with_a_move_that_failed_partway();

    assert!(matches!(
        continue_without_meetings(&mac.place, DATE),
        Err(ContinueError::NotLocked)
    ));

    assert!(!mac.database().exists());
}

fn unfinished_copy_in(mac: &Mac) -> std::path::PathBuf {
    std::fs::create_dir_all(mac.place.models_dir()).unwrap();
    let unfinished = mac.place.models_dir().join("local-0123456789ab.copying");
    std::fs::write(&unfinished, "half a model").unwrap();
    unfinished
}

#[test]
fn opening_deletes_the_unfinished_copy_of_an_interrupted_import() {
    let mac = mac(FakeKeeper::default());
    let unfinished = unfinished_copy_in(&mac);

    mac.open().unwrap();

    assert!(!unfinished.exists());
}

#[test]
fn a_models_folder_that_cannot_be_read_does_not_stop_opening() {
    let mac = mac(FakeKeeper::default());
    std::fs::create_dir_all(&mac.place.dir).unwrap();
    std::fs::write(mac.place.models_dir(), "not a folder").unwrap();

    assert_eq!(meetings(&mac.open().unwrap()), 0);
}
