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
mod tests;
