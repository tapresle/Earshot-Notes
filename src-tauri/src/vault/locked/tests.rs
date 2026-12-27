use std::path::PathBuf;
use std::sync::Arc;

use super::*;
use crate::vault::keeper::KeyKeeper;
use crate::vault::keeper::testing::FakeKeeper;
use crate::vault::open::{continue_without_meetings, open};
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

fn mac_locked_again_before_the_audio_moved(date: &str) -> Mac {
    let mut mac = mac_with_locked_meetings();
    mac.store
        .merge(&mac.folder().join("earshot.db"), &key(1), NAME)
        .unwrap();
    mac.lock_again(date);
    mac.store.create_meeting("Newest").unwrap();
    mac
}

impl Mac {
    fn lock_again(&mut self, date: &str) {
        self.store = Store::open_in_memory().unwrap();
        self.keeper.save(&KeySlot::Current, &key(9)).unwrap();
        continue_without_meetings(&self.place, date).unwrap();
        self.store = open(&self.place, &|| {}).unwrap();
    }

    fn names(&self) -> Vec<String> {
        self.list().into_iter().map(|locked| locked.name).collect()
    }
}

#[test]
fn a_restore_also_finishes_the_restore_that_the_old_database_had_started() {
    let mac = mac_locked_again_before_the_audio_moved("2026-12-27");
    let second = "earshot-locked-2026-12-27";
    assert_eq!(mac.names(), [second, NAME]);

    let restored = restore(&mac.place, &mac.store, second, Some(&key(2).recovery_key())).unwrap();

    assert_eq!(
        restored,
        Restored {
            meetings: 6,
            audio_moved: true
        }
    );
    assert!(mac.names().is_empty());
    assert!(!mac.folder().exists());
    assert_eq!(mac.meetings(), 7);
    assert_eq!(mac.store.get_meeting(6).unwrap().meeting.title, "Meeting 4");
    assert_eq!(mac.audio(6).as_deref(), Some("old audio"));
    assert_eq!(mac.audio(2).as_deref(), Some("new audio"));
    assert!(mac.store.unfinished_restores().unwrap().is_empty());
}

#[test]
fn a_restore_never_touches_a_folder_that_was_locked_later() {
    let mut mac = mac_locked_again_before_the_audio_moved("2026-12-26");
    let second = format!("{NAME}-2");
    delete(&mac.place, &mac.store, NAME).unwrap();
    mac.lock_again("2026-12-26");
    assert_eq!(mac.names().len(), 2);

    restore(
        &mac.place,
        &mac.store,
        &second,
        Some(&key(2).recovery_key()),
    )
    .unwrap();

    assert_eq!(mac.names(), [format!("{NAME}-3")]);
}

#[test]
fn an_old_record_with_the_name_of_the_restored_folder_is_ignored() {
    let mut mac = mac_with_locked_meetings();
    mac.store
        .merge(&mac.folder().join("earshot.db"), &key(1), NAME)
        .unwrap();
    std::fs::remove_dir_all(mac.folder()).unwrap();
    mac.lock_again("2026-12-26");
    assert_eq!(mac.names(), [NAME]);
    std::fs::create_dir_all(mac.place.dir.join("recordings/1")).unwrap();
    std::fs::write(mac.place.dir.join("recordings/1/0-me.wav"), "in the way").unwrap();

    let restored = restore(&mac.place, &mac.store, NAME, Some(&key(2).recovery_key())).unwrap();

    assert!(!restored.audio_moved);
    assert_eq!(mac.audio(2), None);
    assert!(mac.folder().join("recordings/1/0-me.wav").exists());
    assert_eq!(mac.store.unfinished_restores().unwrap().len(), 1);
}

fn block_audio(mac: &Mac, meeting: i64) {
    let folder = mac.place.dir.join(format!("recordings/{meeting}"));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("0-me.wav"), "in the way").unwrap();
}

#[test]
fn one_blocked_restore_does_not_stop_the_others_at_the_next_start() {
    let mac = mac_locked_again_before_the_audio_moved("2026-12-27");
    let second = "earshot-locked-2026-12-27";
    let database = mac.place.dir.join(second).join("earshot.db");
    let merged = mac.store.merge(&database, &key(2), second).unwrap();
    block_audio(&mac, 2);

    assert!(finish_restores(&mac.place, &mac.store).is_err());

    assert_eq!(mac.audio(6).as_deref(), Some("old audio"));
    assert_eq!(mac.audio(2).as_deref(), Some("in the way"));
    assert_eq!(mac.store.unfinished_restores().unwrap(), [merged.restore]);
}

#[test]
fn a_blocked_older_folder_stays_for_the_next_start() {
    let mac = mac_locked_again_before_the_audio_moved("2026-12-27");
    let second = "earshot-locked-2026-12-27";
    block_audio(&mac, 6);

    let restored = restore(&mac.place, &mac.store, second, Some(&key(2).recovery_key())).unwrap();

    assert!(!restored.audio_moved);
    assert!(!mac.place.dir.join(second).exists());
    assert!(mac.folder().join("recordings/4/0-me.wav").exists());
    std::fs::remove_dir_all(mac.place.dir.join("recordings/6")).unwrap();
    finish_restores(&mac.place, &mac.store).unwrap();
    assert_eq!(mac.audio(6).as_deref(), Some("old audio"));
    assert!(!mac.folder().exists());
}
