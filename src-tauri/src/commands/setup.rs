use std::sync::Arc;

use macos_audio::{Permission as MacPermission, SystemAudioTap};
use serde::{Deserialize, Serialize};
use tauri::State;

use super::{CommandError, CommandResult, ErrorKind, blocking, open_with_system};
use crate::store::Store;

const SETUP_COMPLETE: &str = "setup_complete";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Permission {
    NotDetermined,
    Restricted,
    Denied,
    Authorized,
}

impl From<MacPermission> for Permission {
    fn from(value: MacPermission) -> Self {
        match value {
            MacPermission::NotDetermined => Permission::NotDetermined,
            MacPermission::Restricted => Permission::Restricted,
            MacPermission::Denied => Permission::Denied,
            MacPermission::Authorized => Permission::Authorized,
        }
    }
}

#[tauri::command]
pub fn mic_permission() -> Permission {
    macos_audio::mic_permission().into()
}

#[tauri::command]
pub async fn request_mic_permission() -> CommandResult<Permission> {
    tauri::async_runtime::spawn_blocking(|| {
        macos_audio::request_mic_access();
        Permission::from(macos_audio::mic_permission())
    })
    .await
    .map_err(|e| CommandError {
        kind: ErrorKind::Internal,
        message: e.to_string(),
    })
}

#[tauri::command]
pub fn system_audio_permission() -> Option<Permission> {
    macos_audio::system_audio_permission().map(Permission::from)
}

#[tauri::command]
pub async fn request_system_audio_permission() -> CommandResult<Option<Permission>> {
    tauri::async_runtime::spawn_blocking(|| {
        if macos_audio::request_system_audio_access().is_some() {
            return macos_audio::system_audio_permission().map(Permission::from);
        }
        if let Ok((tap, _)) = SystemAudioTap::start(|_, _| {}) {
            std::thread::sleep(std::time::Duration::from_secs(2));
            drop(tap);
        }
        None
    })
    .await
    .map_err(|e| CommandError {
        kind: ErrorKind::Internal,
        message: e.to_string(),
    })
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PrivacyPane {
    Microphone,
    SystemAudio,
    Accessibility,
}

impl PrivacyPane {
    fn url(self) -> &'static str {
        match self {
            PrivacyPane::Microphone => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone"
            }
            PrivacyPane::SystemAudio => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture"
            }
            PrivacyPane::Accessibility => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
            }
        }
    }
}

#[tauri::command]
pub fn open_privacy_settings(pane: PrivacyPane) -> CommandResult<()> {
    open_with_system(pane.url(), "System Settings")
}

#[tauri::command]
pub async fn setup_complete(store: State<'_, Arc<Store>>) -> CommandResult<bool> {
    let store = Arc::clone(&store);
    blocking(move || Ok(store.setting(SETUP_COMPLETE)?.is_some())).await
}

#[tauri::command]
pub async fn set_setup_complete(store: State<'_, Arc<Store>>, complete: bool) -> CommandResult<()> {
    let store = Arc::clone(&store);
    blocking(move || Ok(store.set_setting(SETUP_COMPLETE, complete.then_some("1"))?)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_only_to_privacy_panes() {
        for pane in [
            PrivacyPane::Microphone,
            PrivacyPane::SystemAudio,
            PrivacyPane::Accessibility,
        ] {
            assert!(
                pane.url().starts_with(
                    "x-apple.systempreferences:com.apple.preference.security?Privacy_"
                )
            );
        }
    }

    #[test]
    fn rejects_unknown_panes() {
        assert!(serde_json::from_str::<PrivacyPane>("\"https://example.com\"").is_err());
        assert!(matches!(
            serde_json::from_str::<PrivacyPane>("\"systemAudio\"").unwrap(),
            PrivacyPane::SystemAudio
        ));
    }
}
