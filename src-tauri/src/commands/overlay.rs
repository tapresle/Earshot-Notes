use std::sync::Arc;

use tauri::{AppHandle, Manager, State};

use super::{CommandResult, blocking, recording};
use crate::overlay;
use crate::store::Store;
use crate::store::settings::SHOW_RECORDING_OVERLAY;
use crate::{tray, window};

#[tauri::command]
pub async fn recording_overlay(store: State<'_, Arc<Store>>) -> CommandResult<bool> {
    let store = Arc::clone(&store);
    blocking(move || Ok(store.switch_on_by_default(SHOW_RECORDING_OVERLAY)?)).await
}

#[tauri::command]
pub async fn set_recording_overlay(app: AppHandle, enabled: bool) -> CommandResult<()> {
    blocking(move || {
        let store = app.state::<Arc<Store>>();
        store.set_switch_on_by_default(SHOW_RECORDING_OVERLAY, enabled)?;
        if !enabled {
            recording::unmute(&app);
        }
        overlay::show_status(&app);
        Ok(())
    })
    .await
}

#[tauri::command]
pub fn show_main_window(app: AppHandle) {
    window::show(&app);
}

#[tauri::command]
pub async fn stop_recording_from_overlay(app: AppHandle) -> CommandResult<()> {
    blocking(move || {
        tray::stop_and_open_meeting(&app).inspect_err(|error| {
            log::error!(
                "couldn't stop recording from the recording overlay: {}",
                error.message
            )
        })
    })
    .await
}
