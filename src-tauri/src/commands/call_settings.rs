use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use super::{CommandError, CommandResult, ErrorKind, blocking};
use crate::call_detection::{self, CallStart};
use crate::store::settings::{CALL_START, RECORD_CALLS, STOP_WHEN_CALL_ENDS};
use crate::store::{Store, StoreError};
use macos_audio::NotificationPermission as MacNotificationPermission;

#[tauri::command]
pub async fn record_calls(store: State<'_, Arc<Store>>) -> CommandResult<bool> {
    let store = Arc::clone(&store);
    blocking(move || Ok(store.switch(RECORD_CALLS)?)).await
}

#[tauri::command]
pub async fn set_record_calls(app: AppHandle, enabled: bool) -> CommandResult<()> {
    blocking(move || {
        save_and_watch_calls(&app, enabled, |store, on| {
            store.set_switch(RECORD_CALLS, on)
        })
    })
    .await
}

#[tauri::command]
pub async fn stop_when_call_ends(store: State<'_, Arc<Store>>) -> CommandResult<bool> {
    let store = Arc::clone(&store);
    blocking(move || Ok(store.switch_on_by_default(STOP_WHEN_CALL_ENDS)?)).await
}

#[tauri::command]
pub async fn set_stop_when_call_ends(app: AppHandle, enabled: bool) -> CommandResult<()> {
    blocking(move || {
        save_and_watch_calls(&app, enabled, |store, on| {
            store.set_switch_on_by_default(STOP_WHEN_CALL_ENDS, on)
        })
    })
    .await
}

fn save_and_watch_calls(
    app: &AppHandle,
    enabled: bool,
    save: impl Fn(&Store, bool) -> Result<(), StoreError>,
) -> CommandResult<()> {
    let store = app.state::<Arc<Store>>();
    save(&store, enabled)?;
    let Err(error) = call_detection::sync(app) else {
        return Ok(());
    };
    if !enabled {
        log::error!("couldn't watch for calls: {error}");
        return Ok(());
    }
    save(&store, false)?;
    Err(CommandError {
        kind: ErrorKind::Unavailable,
        message: format!("couldn't watch for calls: {error}"),
    })
}

fn call_start_in(store: &Store) -> CommandResult<CallStart> {
    Ok(CallStart::from_setting(
        store.setting(CALL_START)?.as_deref(),
    ))
}

#[tauri::command]
pub async fn call_start(store: State<'_, Arc<Store>>) -> CommandResult<CallStart> {
    let store = Arc::clone(&store);
    blocking(move || call_start_in(&store)).await
}

#[tauri::command]
pub async fn set_call_start(store: State<'_, Arc<Store>>, start: CallStart) -> CommandResult<()> {
    let store = Arc::clone(&store);
    blocking(move || Ok(store.set_setting(CALL_START, Some(start.as_setting()))?)).await
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum NotificationPermission {
    Unavailable,
    NotAsked,
    Denied,
    Allowed,
}

impl From<MacNotificationPermission> for NotificationPermission {
    fn from(value: MacNotificationPermission) -> Self {
        match value {
            MacNotificationPermission::Unavailable => NotificationPermission::Unavailable,
            MacNotificationPermission::NotAsked => NotificationPermission::NotAsked,
            MacNotificationPermission::Denied => NotificationPermission::Denied,
            MacNotificationPermission::Allowed => NotificationPermission::Allowed,
        }
    }
}

#[tauri::command]
pub async fn notification_permission() -> CommandResult<NotificationPermission> {
    blocking(|| Ok(macos_audio::notification_permission().into())).await
}

#[cfg(test)]
mod tests;
