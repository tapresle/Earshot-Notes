use std::sync::Arc;

use tauri::{AppHandle, Manager, State};

use super::{CommandResult, blocking};
use crate::overlay;
use crate::store::Store;
use crate::store::settings::SHOW_RECORDING_OVERLAY;
use crate::window;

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
        overlay::show_status(&app);
        Ok(())
    })
    .await
}

#[tauri::command]
pub fn show_main_window(app: AppHandle) {
    window::show(&app);
}
