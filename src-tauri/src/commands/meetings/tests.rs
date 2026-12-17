use super::*;
use crate::store::Source;

#[test]
fn deleting_a_meeting_deletes_its_kept_recordings() {
    let dir = tempfile::tempdir().unwrap();
    let recordings = Recordings::new(dir.path().to_path_buf());
    let store = Store::open_in_memory().unwrap();
    let (gone, kept) = (
        store.create_meeting("Gone").unwrap(),
        store.create_meeting("Kept").unwrap(),
    );
    for id in [gone.id, kept.id] {
        recordings.keep(id, 0, Source::Me).unwrap().finish();
    }

    delete_meeting_in(&store, &Recorder::default(), &recordings, gone.id).unwrap();

    assert!(!recordings.file_path(gone.id, 0, Source::Me).exists());
    assert!(recordings.file_path(kept.id, 0, Source::Me).exists());
}
