use std::path::PathBuf;

use super::*;
use crate::commands::testing::recorder_in_use;
use crate::recording::stop_recording;
use crate::recordings::Recordings;
use crate::vault::keeper::testing::FakeKeeper;
use crate::vault::open::LockedReason;
use crate::vault::place::Place;
use crate::vault::testing::key;

fn vault(keeper: FakeKeeper) -> Vault {
    Vault::new(Place {
        dir: PathBuf::from("/tmp/example"),
        keeper: Arc::new(keeper),
        installed_models: None,
    })
}

#[test]
fn the_recovery_key_shows_until_it_is_confirmed() {
    let store = Store::open_in_memory().unwrap();
    let vault = vault(FakeKeeper::holding(key(1)));

    for _ in 0..2 {
        assert_eq!(
            recovery_key_to_save_in(&store, &vault).unwrap(),
            Some(key(1).recovery_key())
        );
    }
    store.set_switch(RECOVERY_KEY_SAVED, true).unwrap();

    assert_eq!(recovery_key_to_save_in(&store, &vault).unwrap(), None);
}

#[test]
fn only_a_confirmed_owner_sees_the_recovery_key() {
    let vault = vault(FakeKeeper::holding(key(1)));

    assert_eq!(
        recovery_key_after(OwnerCheck::Confirmed, &vault).unwrap(),
        Some(key(1).recovery_key())
    );
    assert_eq!(
        recovery_key_after(OwnerCheck::Declined, &vault).unwrap(),
        None
    );
    assert_eq!(
        recovery_key_after(OwnerCheck::Unavailable, &vault)
            .unwrap_err()
            .kind,
        ErrorKind::Unavailable
    );
}

#[test]
fn only_a_locked_database_can_be_unlocked_or_set_aside() {
    let vault = vault(FakeKeeper::default());
    for status in [
        Status::Opening,
        Status::Encrypting,
        Status::Ready,
        Status::Failed {
            message: "example".into(),
        },
    ] {
        vault.set(status);
        assert_eq!(
            require_locked(&vault).unwrap_err().kind,
            ErrorKind::Conflict
        );
    }

    vault.set(Status::Locked {
        reason: LockedReason::NoKey,
    });
    assert!(require_locked(&vault).is_ok());
}

#[test]
fn a_wrong_recovery_key_is_the_users_to_correct() {
    let error = CommandError::from(UnlockError::OtherDatabase);

    assert_eq!(error.kind, ErrorKind::Invalid);
    assert_eq!(
        error.message,
        "this recovery key is for a different database"
    );
}

#[test]
fn meetings_are_restored_only_when_nothing_records() {
    let dir = tempfile::tempdir().unwrap();
    let recordings = Recordings::new(dir.path().join("recordings"));
    let store = Arc::new(Store::open_in_memory().unwrap());
    assert!(require_no_recording(&Recorder::default()).is_ok());

    let recorder = recorder_in_use(&store, &recordings);

    let error = require_no_recording(&recorder).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Conflict);
    stop_recording(&store, &recorder).unwrap();
}

#[test]
fn a_restore_waits_for_another_change_to_finish() {
    let vault = Arc::new(vault(FakeKeeper::default()));
    let store = Arc::new(Store::open_in_memory().unwrap());
    let (done, finished) = std::sync::mpsc::channel();
    let other_change = vault.change_alone();

    let (its_vault, its_store) = (vault.clone(), store.clone());
    let restore = std::thread::spawn(move || {
        let _ = restore_in(&its_vault, &its_store, "earshot-locked-2026-12-26", None);
        done.send(()).unwrap();
    });

    let wait = std::time::Duration::from_millis(300);
    assert!(finished.recv_timeout(wait).is_err());
    drop(other_change);
    finished.recv().unwrap();
    restore.join().unwrap();
}

#[test]
fn only_a_failed_move_stops_the_recovery_screen() {
    let failed_move = ContinueError::SetAside(KeeperError::Keychain(-25308).into());

    assert!(matches!(
        status_after(&failed_move),
        Some(Status::Failed { .. })
    ));
    for nothing_moved in [
        ContinueError::NotLocked,
        ContinueError::Key(KeeperError::Keychain(-25308)),
    ] {
        assert_eq!(status_after(&nothing_moved), None);
    }
}
