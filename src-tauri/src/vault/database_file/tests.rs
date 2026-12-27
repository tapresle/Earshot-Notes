use super::*;

fn file_with(bytes: &[u8]) -> tempfile::NamedTempFile {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), bytes).unwrap();
    file
}

#[test]
fn a_file_that_does_not_exist_is_missing() {
    let dir = tempfile::tempdir().unwrap();

    assert_eq!(
        DatabaseFile::read(&dir.path().join("earshot.db")).unwrap(),
        DatabaseFile::Missing
    );
}

#[test]
fn an_empty_file_is_missing() {
    assert_eq!(
        DatabaseFile::read(file_with(b"").path()).unwrap(),
        DatabaseFile::Missing
    );
}

#[test]
fn a_sqlite_header_means_the_file_is_not_encrypted() {
    assert_eq!(
        DatabaseFile::read(file_with(b"SQLite format 3\0and more").path()).unwrap(),
        DatabaseFile::Unencrypted
    );
}

#[test]
fn any_other_content_is_encrypted_so_nothing_replaces_it() {
    for bytes in [&[0x5a; 4096][..], b"SQLite", b"x"] {
        assert_eq!(
            DatabaseFile::read(file_with(bytes).path()).unwrap(),
            DatabaseFile::Encrypted
        );
    }
}

#[test]
fn a_path_that_cannot_be_read_is_an_error_and_not_a_missing_file() {
    let dir = tempfile::tempdir().unwrap();

    assert!(DatabaseFile::read(dir.path()).is_err());
}
