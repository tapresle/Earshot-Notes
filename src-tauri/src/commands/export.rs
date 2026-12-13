use std::sync::Arc;

use jiff::tz::TimeZone;
use serde::Serialize;
use tauri::{State, Window};

use super::pick::{Dialog, Picker};
use super::{CommandError, CommandResult, ErrorKind, blocking};
use crate::export::{self, ExportReport};
use crate::store::{ExportMeeting, Store, StoreError};

fn one(store: &Store, meeting_id: i64) -> Result<ExportMeeting, CommandError> {
    store
        .export_meetings(Some(&[meeting_id]))?
        .pop()
        .ok_or_else(|| StoreError::MeetingNotFound(meeting_id).into())
}

#[derive(Debug, Serialize)]
pub struct FolderExport {
    folder: String,
    #[serde(flatten)]
    report: ExportReport,
}

#[tauri::command]
pub async fn export_meeting(
    window: Window,
    store: State<'_, Arc<Store>>,
    meeting_id: i64,
) -> CommandResult<Option<String>> {
    let store = Arc::clone(&store);
    blocking(move || save_meeting(&store, &Dialog(window), meeting_id, &TimeZone::system())).await
}

#[tauri::command]
pub async fn export_meetings(
    window: Window,
    store: State<'_, Arc<Store>>,
    meeting_ids: Option<Vec<i64>>,
) -> CommandResult<Option<FolderExport>> {
    let store = Arc::clone(&store);
    blocking(move || {
        save_meetings(
            &store,
            &Dialog(window),
            meeting_ids.as_deref(),
            &TimeZone::system(),
        )
    })
    .await
}

fn save_meeting(
    store: &Store,
    picker: &impl Picker,
    meeting_id: i64,
    tz: &TimeZone,
) -> CommandResult<Option<String>> {
    let suggested = export::file_name(&one(store, meeting_id)?, tz);
    let Some(mut path) = picker.markdown_file(&suggested)? else {
        return Ok(None);
    };
    if path
        .extension()
        .is_none_or(|ext| !ext.eq_ignore_ascii_case("md"))
    {
        path.as_mut_os_string().push(".md");
    }
    let meeting = one(store, meeting_id)?;
    export::write_meeting(&meeting, &path, tz).map_err(|e| CommandError {
        kind: ErrorKind::Unavailable,
        message: format!("couldn't write {}: {e}", path.display()),
    })?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

fn save_meetings(
    store: &Store,
    picker: &impl Picker,
    meeting_ids: Option<&[i64]>,
    tz: &TimeZone,
) -> CommandResult<Option<FolderExport>> {
    let Some(folder) = picker.folder()? else {
        return Ok(None);
    };
    if !folder.is_dir() {
        return Err(CommandError {
            kind: ErrorKind::Invalid,
            message: format!("{} isn't a folder", folder.display()),
        });
    }
    let meetings = store.export_meetings(meeting_ids)?;
    Ok(Some(FolderExport {
        report: export::write_meetings(&meetings, &folder, tz),
        folder: folder.to_string_lossy().into_owned(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::pick::fake::FakePicker;

    fn store_with(titles: &[&str]) -> (Store, Vec<i64>) {
        let store = Store::open_in_memory().unwrap();
        let ids = titles
            .iter()
            .map(|title| store.create_meeting(title).unwrap().id)
            .collect();
        (store, ids)
    }

    fn md_files(dir: &std::path::Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn saves_one_meeting_where_the_dialog_points() {
        let (store, ids) = store_with(&["Design sync"]);
        let dir = tempfile::tempdir().unwrap();
        let picker = FakePicker::choosing(dir.path().join("notes"));

        let saved = save_meeting(&store, &picker, ids[0], &TimeZone::UTC).unwrap();

        let expected = dir.path().join("notes.md");
        assert_eq!(saved, Some(expected.to_string_lossy().into_owned()));
        assert!(
            std::fs::read_to_string(&expected)
                .unwrap()
                .contains("Design sync")
        );
    }

    #[test]
    fn suggests_the_export_file_name_in_the_save_dialog() {
        let (store, ids) = store_with(&["Design sync"]);
        let picker = FakePicker::cancelling();

        save_meeting(&store, &picker, ids[0], &TimeZone::UTC).unwrap();

        let expected = export::file_name(&one(&store, ids[0]).unwrap(), &TimeZone::UTC);
        assert_eq!(
            *picker.asked.borrow(),
            [format!("markdown file {expected}")]
        );
    }

    #[test]
    fn writes_nothing_when_the_save_dialog_is_cancelled() {
        let (store, ids) = store_with(&["Design sync"]);

        let saved =
            save_meeting(&store, &FakePicker::cancelling(), ids[0], &TimeZone::UTC).unwrap();

        assert_eq!(saved, None);
    }

    #[test]
    fn asks_for_no_location_for_a_missing_meeting() {
        let (store, _) = store_with(&[]);
        let picker = FakePicker::cancelling();

        let error = save_meeting(&store, &picker, 42, &TimeZone::UTC).unwrap_err();

        assert!(matches!(error.kind, ErrorKind::NotFound { .. }));
        assert!(picker.asked.borrow().is_empty());
    }

    #[test]
    fn exports_the_chosen_meetings_into_the_chosen_folder() {
        let (store, ids) = store_with(&["Design sync", "Retro", "Planning"]);
        let dir = tempfile::tempdir().unwrap();
        let picker = FakePicker::choosing(dir.path());

        let export = save_meetings(&store, &picker, Some(&[ids[0], ids[2]]), &TimeZone::UTC)
            .unwrap()
            .unwrap();

        assert_eq!(export.folder, dir.path().to_string_lossy());
        assert_eq!(export.report.written.len(), 2);
        assert!(export.report.failed.is_empty());
        assert_eq!(md_files(dir.path()).len(), 2);
        assert_eq!(*picker.asked.borrow(), ["folder"]);
    }

    #[test]
    fn exports_nothing_when_the_folder_dialog_is_cancelled() {
        let (store, _) = store_with(&["Design sync"]);

        let export =
            save_meetings(&store, &FakePicker::cancelling(), None, &TimeZone::UTC).unwrap();

        assert!(export.is_none());
    }

    #[test]
    fn refuses_a_chosen_folder_that_is_not_a_folder() {
        let (store, _) = store_with(&["Design sync"]);
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("plain.txt");
        std::fs::write(&file, "text").unwrap();

        let error =
            save_meetings(&store, &FakePicker::choosing(&file), None, &TimeZone::UTC).unwrap_err();

        assert_eq!(error.kind, ErrorKind::Invalid);
    }

    #[test]
    fn sends_the_folder_with_the_report() {
        let export = FolderExport {
            folder: "/out".into(),
            report: ExportReport::default(),
        };

        assert_eq!(
            serde_json::to_value(export).unwrap(),
            serde_json::json!({ "folder": "/out", "written": [], "failed": [] })
        );
    }
}
