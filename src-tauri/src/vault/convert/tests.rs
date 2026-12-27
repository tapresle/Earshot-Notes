use std::path::PathBuf;

use super::*;
use crate::store::Store;
use crate::vault::database_file::DatabaseFile;
use crate::vault::testing::{SECRET, folder_holds_text, key, unencrypted_database};

fn database(dir: &tempfile::TempDir) -> PathBuf {
    dir.path().join("earshot.db")
}

fn finds_the_secret(path: &Path) -> bool {
    let store = Store::open(path, &key(1)).unwrap();
    store
        .search_meetings(SECRET, None, 10)
        .unwrap()
        .meetings
        .len()
        == 5
}

fn is_unencrypted_and_complete(path: &Path) -> bool {
    let conn = Connection::open(path).unwrap();
    let lines: i64 = conn
        .query_row("SELECT count(*) FROM transcript_segments", [], |row| {
            row.get(0)
        })
        .unwrap();
    DatabaseFile::read(path).unwrap() == DatabaseFile::Unencrypted && lines == 20
}

#[test]
fn a_converted_database_has_every_meeting() {
    let dir = tempfile::tempdir().unwrap();
    drop(unencrypted_database(&database(&dir)));

    convert(&database(&dir), &key(1)).unwrap();

    assert!(finds_the_secret(&database(&dir)));
}

#[test]
fn a_converted_database_keeps_its_schema_version() {
    let dir = tempfile::tempdir().unwrap();
    let original = unencrypted_database(&database(&dir));
    original.pragma_update(None, "user_version", 12).unwrap();
    drop(original);

    convert(&database(&dir), &key(1)).unwrap();

    let version: i64 = encrypted::connect(&database(&dir), &key(1))
        .unwrap()
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(version, 12);
}

#[test]
fn no_readable_file_stays_after_a_conversion() {
    let dir = tempfile::tempdir().unwrap();
    drop(unencrypted_database(&database(&dir)));

    convert(&database(&dir), &key(1)).unwrap();

    let files = std::fs::read_dir(dir.path()).unwrap().count();
    assert_eq!(files, 1);
    assert!(!folder_holds_text(dir.path(), SECRET));
}

#[test]
fn rows_that_are_only_in_the_write_ahead_log_are_converted() {
    let dir = tempfile::tempdir().unwrap();
    let source = tempfile::tempdir().unwrap();
    let open = unencrypted_database(&database(&source));
    for name in ["earshot.db", "earshot.db-wal"] {
        std::fs::copy(source.path().join(name), dir.path().join(name)).unwrap();
    }
    drop(open);
    assert!(
        std::fs::metadata(dir.path().join("earshot.db-wal"))
            .unwrap()
            .len()
            > 0
    );

    convert(&database(&dir), &key(1)).unwrap();

    assert!(finds_the_secret(&database(&dir)));
}

#[test]
fn a_copy_left_by_a_quit_is_replaced() {
    let dir = tempfile::tempdir().unwrap();
    drop(unencrypted_database(&database(&dir)));
    for name in ["earshot.db.encrypting", "earshot.db.encrypting-journal"] {
        std::fs::write(dir.path().join(name), "half of a copy").unwrap();
    }

    convert(&database(&dir), &key(1)).unwrap();

    assert!(finds_the_secret(&database(&dir)));
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn a_quit_before_the_replacement_leaves_the_original_ready_for_the_next_start() {
    let dir = tempfile::tempdir().unwrap();
    drop(unencrypted_database(&database(&dir)));

    let copy = make_checked_copy(&database(&dir), &key(1)).unwrap();
    drop(copy.locked_original);

    assert!(copy.path.exists());
    assert!(is_unencrypted_and_complete(&database(&dir)));
    convert(&database(&dir), &key(1)).unwrap();
    assert!(finds_the_secret(&database(&dir)));
}

#[test]
fn a_copy_that_cannot_be_written_leaves_the_original() {
    let dir = tempfile::tempdir().unwrap();
    drop(unencrypted_database(&database(&dir)));
    std::fs::create_dir(dir.path().join("earshot.db.encrypting")).unwrap();

    assert!(convert(&database(&dir), &key(1)).is_err());

    assert!(is_unencrypted_and_complete(&database(&dir)));
}

#[test]
fn a_database_that_another_program_uses_is_not_converted() {
    let dir = tempfile::tempdir().unwrap();
    let other_program = unencrypted_database(&database(&dir));

    assert!(matches!(
        convert(&database(&dir), &key(1)),
        Err(ConvertError::InUse)
    ));

    drop(other_program);
    assert!(is_unencrypted_and_complete(&database(&dir)));
}

#[test]
#[ignore = "makes and mounts a small disk image"]
fn a_full_disk_leaves_the_original() {
    let dir = tempfile::tempdir().unwrap();
    let image = dir.path().join("small.dmg");
    let volume = dir.path().join("volume");
    let hdiutil = |arguments: &[&str]| {
        let done = std::process::Command::new("hdiutil")
            .args(arguments)
            .output()
            .unwrap();
        assert!(done.status.success(), "{done:?}");
    };
    let (image, volume_path) = (image.to_str().unwrap(), volume.to_str().unwrap());
    hdiutil(&[
        "create", "-size", "4m", "-fs", "HFS+", "-volname", "small", image,
    ]);
    hdiutil(&["attach", "-nobrowse", "-mountpoint", volume_path, image]);
    let path = volume.join("earshot.db");
    let original = unencrypted_database(&path);
    original
        .execute(
            "UPDATE notes SET body_markdown = hex(randomblob(900000)) WHERE meeting_id = 1",
            [],
        )
        .unwrap();
    drop(original);

    let converted = convert(&path, &key(1));
    let left = is_unencrypted_and_complete(&path);
    hdiutil(&["detach", "-force", volume_path]);

    assert!(
        matches!(converted, Err(ConvertError::DiskFull)),
        "{converted:?}"
    );
    assert!(left);
}
