use super::*;
use crate::vault::keeper::KeySlot;
use crate::vault::testing::key;

fn installed() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("com.tedpresley.earshot");
    (dir, folder)
}

#[test]
fn a_build_with_the_protected_keychain_uses_the_installed_folder() {
    let (_dir, folder) = installed();

    let place = Place::new(&folder, Some("EXAMPLE000.com.example.notes".into()));

    assert_eq!(place.dir, folder);
    assert_eq!(place.installed_models, None);
}

#[test]
fn a_build_without_the_protected_keychain_uses_its_own_folder() {
    let (_dir, folder) = installed();

    let place = Place::new(&folder, None);

    assert_eq!(
        place.dir,
        folder.with_file_name("com.tedpresley.earshot.dev")
    );
    assert_eq!(place.installed_models, Some(folder.join("models")));
}

#[test]
fn a_build_without_the_protected_keychain_keeps_its_key_in_its_own_folder() {
    let (_dir, folder) = installed();
    std::fs::create_dir_all(&folder).unwrap();
    let place = Place::new(&folder, None);
    std::fs::create_dir_all(&place.dir).unwrap();

    place.keeper.save(&KeySlot::Current, &key(1)).unwrap();

    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
    assert_eq!(std::fs::read_dir(&place.dir).unwrap().count(), 1);
}
