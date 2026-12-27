use std::path::PathBuf;
use std::sync::Arc;

use super::*;
use crate::vault::keeper::KeyKeeper;
use crate::vault::keeper::testing::FakeKeeper;
use crate::vault::testing::{encrypted_database, key};

const NAME: &str = "earshot-locked-2026-12-26";

struct Mac {
    _dir: tempfile::TempDir,
    place: Place,
    keeper: Arc<FakeKeeper>,
    store: Store,
}

fn mac_with_locked_meetings() -> Mac {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join(NAME);
    std::fs::create_dir_all(folder.join("recordings/4")).unwrap();
    encrypted_database(&folder.join("earshot.db"), &key(1));
    std::fs::write(folder.join("recordings/4/0-me.wav"), "old audio").unwrap();
    std::fs::create_dir_all(dir.path().join("recordings/1")).unwrap();
    std::fs::write(dir.path().join("recordings/1/0-me.wav"), "new audio").unwrap();
    let store = Store::open(&dir.path().join("earshot.db"), &key(2)).unwrap();
    store.create_meeting("Newer").unwrap();
    let keeper = Arc::new(FakeKeeper::holding(key(2)));
    Mac {
        place: Place {
            dir: dir.path().to_path_buf(),
            keeper: keeper.clone(),
            installed_models: None,
        },
        _dir: dir,
        keeper,
        store,
    }
}

impl Mac {
    fn audio(&self, meeting: i64) -> Option<String> {
        std::fs::read_to_string(
            self.place
                .dir
                .join(format!("recordings/{meeting}/0-me.wav")),
        )
        .ok()
    }

    fn meetings(&self) -> usize {
        self.store.list_meetings(None, 50).unwrap().meetings.len()
    }

    fn folder(&self) -> PathBuf {
        self.place.dir.join(NAME)
    }

    fn list(&self) -> Vec<LockedMeetings> {
        list(&self.place, &self.store).unwrap()
    }

    fn keep_old_key(&self, byte: u8) {
        self.keeper
            .save(&KeySlot::Locked(NAME.into()), &key(byte))
            .unwrap();
    }
}

#[test]
fn lists_a_locked_database_with_its_date_and_size() {
    let mac = mac_with_locked_meetings();

    let locked = mac.list();

    assert_eq!(locked.len(), 1);
    assert_eq!(
        (locked[0].name.as_str(), locked[0].date.as_str()),
        (NAME, "2026-12-26")
    );
    assert!(locked[0].size_bytes > 9);
    assert!(locked[0].needs_recovery_key);
}

#[test]
fn a_saved_key_that_opens_the_database_makes_the_recovery_key_optional() {
    let mac = mac_with_locked_meetings();

    mac.keep_old_key(9);
    assert!(mac.list()[0].needs_recovery_key);
    mac.keep_old_key(1);
    assert!(!mac.list()[0].needs_recovery_key);
}

#[test]
fn a_restore_brings_back_meetings_and_audio_under_the_same_new_number() {
    let mac = mac_with_locked_meetings();

    let restored = restore(&mac.place, &mac.store, NAME, Some(&key(1).recovery_key())).unwrap();

    assert_eq!(
        restored,
        Restored {
            meetings: 5,
            audio_moved: true
        }
    );
    assert_eq!(mac.meetings(), 6);
    assert_eq!(mac.store.get_meeting(5).unwrap().meeting.title, "Meeting 4");
    assert_eq!(mac.audio(5).as_deref(), Some("old audio"));
    assert_eq!(mac.audio(1).as_deref(), Some("new audio"));
    assert!(!mac.folder().exists());
    assert!(mac.list().is_empty());
}

#[test]
fn a_restore_with_the_saved_key_needs_no_typing_and_forgets_that_key() {
    let mac = mac_with_locked_meetings();
    mac.keep_old_key(1);

    restore(&mac.place, &mac.store, NAME, None).unwrap();

    assert_eq!(mac.meetings(), 6);
    assert_eq!(
        mac.keeper.read(&KeySlot::Locked(NAME.into())).unwrap(),
        None
    );
    assert_eq!(mac.keeper.read(&KeySlot::Current).unwrap(), Some(key(2)));
}

#[test]
fn a_wrong_recovery_key_changes_nothing() {
    let mac = mac_with_locked_meetings();

    for typed in [None, Some(key(9).recovery_key()), Some("typo".into())] {
        assert!(restore(&mac.place, &mac.store, NAME, typed.as_deref()).is_err());
    }

    assert_eq!(mac.meetings(), 1);
    assert!(Store::open(&mac.folder().join("earshot.db"), &key(1)).is_ok());
    assert!(mac.folder().join("recordings/4/0-me.wav").exists());
    assert_eq!(std::fs::read_dir(mac.folder()).unwrap().count(), 2);
}

#[test]
fn audio_that_a_quit_left_behind_moves_at_the_next_start() {
    let mac = mac_with_locked_meetings();
    let merged = mac
        .store
        .merge(&mac.folder().join("earshot.db"), &key(1), NAME)
        .unwrap();
    assert_eq!(merged.meetings, 5);
    assert!(mac.list().is_empty());

    finish_restores(&mac.place, &mac.store).unwrap();

    assert_eq!(mac.audio(5).as_deref(), Some("old audio"));
    assert!(!mac.folder().exists());
    assert_eq!(mac.meetings(), 6);
}

#[test]
fn audio_that_cant_move_stays_and_the_restore_says_so() {
    let mac = mac_with_locked_meetings();
    std::fs::create_dir_all(mac.place.dir.join("recordings/5")).unwrap();
    std::fs::write(mac.place.dir.join("recordings/5/0-me.wav"), "other audio").unwrap();

    let restored = restore(&mac.place, &mac.store, NAME, Some(&key(1).recovery_key())).unwrap();

    assert_eq!(
        restored,
        Restored {
            meetings: 5,
            audio_moved: false
        }
    );
    assert_eq!(mac.audio(5).as_deref(), Some("other audio"));
    assert!(mac.folder().join("recordings/4/0-me.wav").exists());
    assert_eq!(mac.store.unfinished_restores().unwrap().len(), 1);
}

#[test]
fn deleting_locked_meetings_deletes_their_audio_and_key_and_nothing_else() {
    let mac = mac_with_locked_meetings();
    mac.keep_old_key(1);

    delete(&mac.place, &mac.store, NAME).unwrap();

    assert!(!mac.folder().exists());
    assert_eq!(
        mac.keeper.read(&KeySlot::Locked(NAME.into())).unwrap(),
        None
    );
    assert_eq!(mac.meetings(), 1);
    assert_eq!(mac.audio(1).as_deref(), Some("new audio"));
}

#[test]
fn only_a_listed_folder_can_be_deleted_or_restored() {
    let mac = mac_with_locked_meetings();

    for name in ["recordings", "..", "earshot-locked-../recordings", ""] {
        assert!(matches!(
            delete(&mac.place, &mac.store, name),
            Err(LockedError::NotFound)
        ));
        assert!(matches!(
            restore(&mac.place, &mac.store, name, None),
            Err(LockedError::NotFound)
        ));
    }

    assert_eq!(mac.audio(1).as_deref(), Some("new audio"));
}
