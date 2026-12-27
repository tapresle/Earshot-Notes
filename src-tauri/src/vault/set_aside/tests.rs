use super::*;
use crate::store::Store;
use crate::vault::keeper::testing::FakeKeeper;
use crate::vault::testing::{encrypted_database, key};

const NAME: &str = "earshot-locked-2026-12-26";

fn slot() -> KeySlot {
    KeySlot::Locked(NAME.into())
}

fn data_folder() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    encrypted_database(&dir.path().join("earshot.db"), &key(1));
    std::fs::create_dir_all(dir.path().join("recordings/1")).unwrap();
    std::fs::write(dir.path().join("recordings/1/0-me.wav"), "audio").unwrap();
    std::fs::create_dir_all(dir.path().join("models")).unwrap();
    std::fs::write(dir.path().join("models/example.gguf"), "model").unwrap();
    dir
}

fn assert_all_moved(dir: &Path, keeper: &dyn KeyKeeper) {
    let folder = dir.join(NAME);
    assert!(Store::open(&folder.join("earshot.db"), &key(1)).is_ok());
    assert_eq!(
        std::fs::read_to_string(folder.join("recordings/1/0-me.wav")).unwrap(),
        "audio"
    );
    for gone in ["earshot.db", "earshot.db-wal", "recordings"] {
        assert!(!dir.join(gone).exists(), "{gone}");
    }
    assert!(dir.join("models/example.gguf").exists());
    assert_eq!(keeper.read(&KeySlot::Current).unwrap(), None);
    assert_eq!(keeper.read(&slot()).unwrap(), Some(key(1)));
}

#[test]
fn the_database_and_its_audio_move_together_and_models_stay() {
    let dir = data_folder();
    let keeper = FakeKeeper::holding(key(1));

    let name = set_aside(dir.path(), &keeper, "2026-12-26").unwrap();

    assert_eq!(name, NAME);
    assert_all_moved(dir.path(), &keeper);
}

#[test]
fn a_database_without_a_saved_key_can_be_set_aside() {
    let dir = data_folder();
    let keeper = FakeKeeper::default();

    set_aside(dir.path(), &keeper, "2026-12-26").unwrap();

    assert!(dir.path().join(NAME).join("earshot.db").exists());
    assert_eq!(keeper.read(&slot()).unwrap(), None);
}

#[test]
fn a_second_database_on_one_day_gets_its_own_folder() {
    let dir = data_folder();
    let keeper = FakeKeeper::holding(key(1));
    set_aside(dir.path(), &keeper, "2026-12-26").unwrap();
    encrypted_database(&dir.path().join("earshot.db"), &key(2));
    keeper.save(&KeySlot::Current, &key(2)).unwrap();

    let second = set_aside(dir.path(), &keeper, "2026-12-26").unwrap();

    assert_eq!(second, format!("{NAME}-2"));
    assert!(Store::open(&dir.path().join(NAME).join("earshot.db"), &key(1)).is_ok());
    assert!(Store::open(&dir.path().join(&second).join("earshot.db"), &key(2)).is_ok());
}

#[test]
fn a_move_that_a_quit_stopped_continues_at_the_next_start() {
    for already_moved in 0..4 {
        let dir = data_folder();
        let keeper = FakeKeeper::holding(key(1));
        let moving = begin(dir.path(), &keeper, "2026-12-26").unwrap();
        for name in MOVED.iter().take(already_moved) {
            let _ = std::fs::rename(dir.path().join(name), moving.join(name));
        }

        finish_moves(dir.path(), &keeper).unwrap();

        assert_all_moved(dir.path(), &keeper);
    }
}

#[test]
fn a_key_that_cannot_be_kept_stops_the_move() {
    let dir = data_folder();
    let keeper = FakeKeeper::holding(key(1));
    keeper.fail_with(Some(-25308));

    assert!(set_aside(dir.path(), &keeper, "2026-12-26").is_err());

    keeper.fail_with(None);
    finish_moves(dir.path(), &keeper).unwrap();
    assert!(dir.path().join("earshot.db").exists());
    assert_eq!(keeper.read(&KeySlot::Current).unwrap(), Some(key(1)));
}

#[test]
fn a_start_without_an_unfinished_move_changes_nothing() {
    let dir = data_folder();
    let keeper = FakeKeeper::holding(key(1));

    finish_moves(dir.path(), &keeper).unwrap();

    assert!(dir.path().join("earshot.db").exists());
    assert_eq!(keeper.read(&KeySlot::Current).unwrap(), Some(key(1)));
}

#[test]
fn a_move_never_replaces_a_file_that_already_moved() {
    let dir = data_folder();
    let keeper = FakeKeeper::holding(key(1));
    let moving = begin(dir.path(), &keeper, "2026-12-26").unwrap();
    std::fs::rename(dir.path().join("earshot.db"), moving.join("earshot.db")).unwrap();
    std::fs::write(dir.path().join("earshot.db"), "").unwrap();

    assert!(finish_moves(dir.path(), &keeper).is_err());

    assert!(Store::open(&moving.join("earshot.db"), &key(1)).is_ok());
}

#[test]
fn a_folder_with_a_different_name_starts_no_move() {
    let dir = data_folder();
    let keeper = FakeKeeper::holding(key(1));
    std::fs::create_dir(dir.path().join("example.moving")).unwrap();

    finish_moves(dir.path(), &keeper).unwrap();

    assert!(dir.path().join("earshot.db").exists());
    assert_eq!(keeper.read(&KeySlot::Current).unwrap(), Some(key(1)));
}

#[test]
fn a_new_folder_never_gets_the_name_of_one_that_is_gone() {
    let dir = data_folder();
    std::fs::create_dir(dir.path().join(format!("{NAME}-2"))).unwrap();

    let name = set_aside(dir.path(), &FakeKeeper::holding(key(1)), "2026-12-26").unwrap();

    assert_eq!(name, format!("{NAME}-3"));
}
