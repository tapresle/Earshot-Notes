use std::sync::Arc;

use tauri::{AppHandle, Emitter, Manager, State};

use super::{CommandResult, blocking};
use crate::marks::Mark;
use crate::recording::Recorder;
use crate::store::Store;

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct MarksChanged {
    meeting_id: i64,
}

fn announce(app: &AppHandle, meeting_id: i64) {
    if let Err(error) = app.emit(crate::events::MARKS_CHANGED, MarksChanged { meeting_id }) {
        log::warn!("couldn't tell the UI that the marks changed: {error}");
    }
}

#[tauri::command]
pub async fn mark_moment(app: AppHandle) -> CommandResult<()> {
    blocking(move || {
        let moment = app.state::<Arc<Recorder>>().moment()?;
        app.state::<Arc<Store>>()
            .insert_mark(moment.meeting_id, moment.at_ms)?;
        announce(&app, moment.meeting_id);
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn list_marks(store: State<'_, Arc<Store>>, meeting_id: i64) -> CommandResult<Vec<Mark>> {
    let store = Arc::clone(&store);
    blocking(move || Ok(store.list_marks(meeting_id)?)).await
}

#[tauri::command]
pub async fn remove_marks(app: AppHandle, segment_id: i64) -> CommandResult<()> {
    blocking(move || {
        let meeting_id = app.state::<Arc<Store>>().remove_marks_on(segment_id)?;
        announce(&app, meeting_id);
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn remove_mark(app: AppHandle, mark_id: i64) -> CommandResult<()> {
    blocking(move || {
        if let Some(meeting_id) = app.state::<Arc<Store>>().remove_mark(mark_id)? {
            announce(&app, meeting_id);
        }
        Ok(())
    })
    .await
}
