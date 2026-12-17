use std::sync::Arc;

use serde::Serialize;
use tauri::State;

use super::{CommandError, CommandResult, ErrorKind, blocking};
use crate::audio::mic::{self, InputDevice};
use crate::chunker::Sensitivity;
use crate::store::settings::{COLOR_SPEAKERS, INPUT_DEVICE, RECORD_NEW_MEETINGS, sensitivity_key};
use crate::store::{Source, Store};
use macos_audio::LoginItem;

#[tauri::command]
pub async fn input_devices() -> CommandResult<Vec<InputDevice>> {
    tauri::async_runtime::spawn_blocking(mic::input_devices)
        .await
        .map_err(|e| CommandError {
            kind: ErrorKind::Internal,
            message: e.to_string(),
        })?
        .map_err(|e| CommandError {
            kind: ErrorKind::Unavailable,
            message: e.to_string(),
        })
}

#[tauri::command]
pub async fn input_device(store: State<'_, Arc<Store>>) -> CommandResult<Option<String>> {
    let store = Arc::clone(&store);
    blocking(move || Ok(store.setting(INPUT_DEVICE)?)).await
}

#[tauri::command]
pub async fn set_input_device(
    store: State<'_, Arc<Store>>,
    device_id: Option<String>,
) -> CommandResult<()> {
    let store = Arc::clone(&store);
    blocking(move || Ok(store.set_setting(INPUT_DEVICE, device_id.as_deref())?)).await
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchAtLogin {
    enabled: bool,
    needs_approval: bool,
    available: bool,
}

impl From<LoginItem> for LaunchAtLogin {
    fn from(item: LoginItem) -> Self {
        LaunchAtLogin {
            enabled: matches!(item, LoginItem::On | LoginItem::NeedsApproval),
            needs_approval: item == LoginItem::NeedsApproval,
            available: item != LoginItem::Unavailable,
        }
    }
}

#[tauri::command]
pub async fn launch_at_login() -> CommandResult<LaunchAtLogin> {
    blocking(|| Ok(macos_audio::login_item().into())).await
}

#[tauri::command]
pub async fn set_launch_at_login(enabled: bool) -> CommandResult<LaunchAtLogin> {
    blocking(move || {
        macos_audio::set_login_item(enabled).map_err(|error| CommandError {
            kind: ErrorKind::Unavailable,
            message: format!("couldn't change opening at login: {error}"),
        })?;
        let item = macos_audio::login_item();
        log::info!(
            "opening at login turned {}; macOS reports {item:?}",
            if enabled { "on" } else { "off" }
        );
        Ok(item.into())
    })
    .await
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeechSensitivity {
    me: Sensitivity,
    them: Sensitivity,
}

fn speech_sensitivity_in(store: &Store) -> CommandResult<SpeechSensitivity> {
    let level = |source| -> CommandResult<Sensitivity> {
        Ok(Sensitivity::from_setting(
            store.setting(sensitivity_key(source))?.as_deref(),
        ))
    };
    Ok(SpeechSensitivity {
        me: level(Source::Me)?,
        them: level(Source::Them)?,
    })
}

fn set_speech_sensitivity_in(
    store: &Store,
    source: Source,
    level: Sensitivity,
) -> CommandResult<()> {
    Ok(store.set_setting(sensitivity_key(source), Some(level.as_setting()))?)
}

#[tauri::command]
pub async fn speech_sensitivity(store: State<'_, Arc<Store>>) -> CommandResult<SpeechSensitivity> {
    let store = Arc::clone(&store);
    blocking(move || speech_sensitivity_in(&store)).await
}

#[tauri::command]
pub async fn set_speech_sensitivity(
    store: State<'_, Arc<Store>>,
    source: Source,
    level: Sensitivity,
) -> CommandResult<()> {
    let store = Arc::clone(&store);
    blocking(move || set_speech_sensitivity_in(&store, source, level)).await
}

#[tauri::command]
pub async fn record_new_meetings(store: State<'_, Arc<Store>>) -> CommandResult<bool> {
    let store = Arc::clone(&store);
    blocking(move || Ok(store.switch(RECORD_NEW_MEETINGS)?)).await
}

#[tauri::command]
pub async fn set_record_new_meetings(
    store: State<'_, Arc<Store>>,
    enabled: bool,
) -> CommandResult<()> {
    let store = Arc::clone(&store);
    blocking(move || Ok(store.set_switch(RECORD_NEW_MEETINGS, enabled)?)).await
}

#[tauri::command]
pub async fn color_speakers(store: State<'_, Arc<Store>>) -> CommandResult<bool> {
    let store = Arc::clone(&store);
    blocking(move || Ok(store.switch(COLOR_SPEAKERS)?)).await
}

#[tauri::command]
pub async fn set_color_speakers(store: State<'_, Arc<Store>>, enabled: bool) -> CommandResult<()> {
    let store = Arc::clone(&store);
    blocking(move || Ok(store.set_switch(COLOR_SPEAKERS, enabled)?)).await
}

#[cfg(test)]
mod tests;
