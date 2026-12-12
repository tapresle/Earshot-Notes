use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use super::models::HuggingFaceSource;
use super::models::models_dir;
use super::{CommandError, CommandResult, ErrorKind, blocking};
use crate::audio::mic::{self, InputDevice};
use crate::call_detection::{self, CallStart};
use crate::chunker::Sensitivity;
use crate::llm::resident::KeepLoaded;
use crate::llm::worker::ModelWorker;
use crate::models::{self, RemoveError};
use crate::store::settings::{
    CALL_START, COLOR_SPEAKERS, INPUT_DEVICE, KEEP_MODEL_LOADED, RECORD_CALLS, RECORD_NEW_MEETINGS,
    STOP_WHEN_CALL_ENDS, SUMMARIZE_ON_STOP, sensitivity_key,
};
use crate::store::{ModelRecord, Source, Store, StoreError};
use crate::summarize::instructions;
use crate::summarize::prompt::{DEFAULT_INSTRUCTIONS, READING_RULES};
use macos_audio::{LoginItem, NotificationPermission as MacNotificationPermission};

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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledModel {
    #[serde(flatten)]
    model: ModelRecord,
    hugging_face: Option<HuggingFaceSource>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledModels {
    models: Vec<InstalledModel>,
    selected_id: Option<String>,
}

#[tauri::command]
pub async fn installed_models(store: State<'_, Arc<Store>>) -> CommandResult<InstalledModels> {
    let store = Arc::clone(&store);
    blocking(move || installed(&store)).await
}

fn installed(store: &Store) -> CommandResult<InstalledModels> {
    let mut models = store.list_models()?;
    models::sort_for_display(&mut models);
    Ok(InstalledModels {
        models: models
            .into_iter()
            .map(|model| InstalledModel {
                hugging_face: models::known_by_id(&model.id).map(Into::into),
                model,
            })
            .collect(),
        selected_id: store.selected_model()?.map(|m| m.id),
    })
}

#[tauri::command]
pub async fn select_model(
    store: State<'_, Arc<Store>>,
    worker: State<'_, Arc<ModelWorker>>,
    model_id: String,
) -> CommandResult<()> {
    let (store, worker) = (Arc::clone(&store), Arc::clone(&worker));
    blocking(move || {
        store.select_model(&model_id)?;
        worker.unload();
        Ok(())
    })
    .await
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

#[tauri::command]
pub async fn summarize_on_stop(store: State<'_, Arc<Store>>) -> CommandResult<bool> {
    let store = Arc::clone(&store);
    blocking(move || Ok(store.switch(SUMMARIZE_ON_STOP)?)).await
}

#[tauri::command]
pub async fn set_summarize_on_stop(
    store: State<'_, Arc<Store>>,
    enabled: bool,
) -> CommandResult<()> {
    let store = Arc::clone(&store);
    blocking(move || Ok(store.set_switch(SUMMARIZE_ON_STOP, enabled)?)).await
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

fn keep_model_loaded_in(store: &Store) -> CommandResult<KeepLoaded> {
    Ok(KeepLoaded::from_setting(
        store.setting(KEEP_MODEL_LOADED)?.as_deref(),
    ))
}

#[tauri::command]
pub async fn keep_model_loaded(store: State<'_, Arc<Store>>) -> CommandResult<KeepLoaded> {
    let store = Arc::clone(&store);
    blocking(move || keep_model_loaded_in(&store)).await
}

#[tauri::command]
pub async fn set_keep_model_loaded(
    store: State<'_, Arc<Store>>,
    worker: State<'_, Arc<ModelWorker>>,
    keep: KeepLoaded,
) -> CommandResult<()> {
    let (store, worker) = (Arc::clone(&store), Arc::clone(&worker));
    blocking(move || {
        store.set_setting(KEEP_MODEL_LOADED, Some(keep.as_setting()))?;
        worker.keep_loaded(keep);
        Ok(())
    })
    .await
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SummaryInstructions {
    default: &'static str,
    rules: &'static str,
    custom: Option<String>,
    max_chars: usize,
}

impl SummaryInstructions {
    fn with(custom: Option<String>) -> Self {
        Self {
            default: DEFAULT_INSTRUCTIONS,
            rules: READING_RULES,
            custom,
            max_chars: instructions::MAX_CHARS,
        }
    }
}

impl From<instructions::SaveError> for CommandError {
    fn from(error: instructions::SaveError) -> Self {
        match error {
            instructions::SaveError::Store(store) => store.into(),
            instructions::SaveError::TooLong => Self {
                kind: ErrorKind::Invalid,
                message: error.to_string(),
            },
        }
    }
}

#[tauri::command]
pub async fn summary_instructions(
    store: State<'_, Arc<Store>>,
) -> CommandResult<SummaryInstructions> {
    let store = Arc::clone(&store);
    blocking(move || Ok(SummaryInstructions::with(instructions::custom(&store)?))).await
}

#[tauri::command]
pub async fn set_summary_instructions(
    store: State<'_, Arc<Store>>,
    text: Option<String>,
) -> CommandResult<SummaryInstructions> {
    let store = Arc::clone(&store);
    blocking(move || {
        let saved = instructions::save(&store, text.as_deref())?;
        Ok(SummaryInstructions::with(saved))
    })
    .await
}

impl From<RemoveError> for CommandError {
    fn from(error: RemoveError) -> Self {
        match error {
            RemoveError::Store(store) => store.into(),
            RemoveError::Io(_) => Self {
                kind: ErrorKind::Unavailable,
                message: error.to_string(),
            },
        }
    }
}

#[tauri::command]
pub async fn remove_model(
    app: AppHandle,
    store: State<'_, Arc<Store>>,
    worker: State<'_, Arc<ModelWorker>>,
    model_id: String,
) -> CommandResult<()> {
    let dir = models_dir(&app)?;
    let (store, worker) = (Arc::clone(&store), Arc::clone(&worker));
    blocking(move || {
        worker.when_idle(|| {
            worker.unload();
            models::remove(&model_id, &dir, &store)
        })??;
        Ok(())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::ModelSource;

    fn record(id: &str) -> ModelRecord {
        ModelRecord {
            id: id.into(),
            display_name: "Model".into(),
            file_path: "/models/m.gguf".into(),
            size_bytes: 1,
            sha256: "abc".into(),
            source: ModelSource::Import,
            source_url: None,
            version: None,
            min_runtime: None,
            added_at: 0,
        }
    }

    #[test]
    fn installed_models_carry_their_hugging_face_source_when_known() {
        let known = InstalledModel {
            hugging_face: models::known_by_id("qwen3.5-9b-q4_k_m").map(Into::into),
            model: record("qwen3.5-9b-q4_k_m"),
        };
        let imported = InstalledModel {
            hugging_face: models::known_by_id("local-abc").map(Into::into),
            model: record("local-abc"),
        };

        let known = serde_json::to_value(known).unwrap();
        assert_eq!(known["displayName"], "Model");
        assert_eq!(
            known["huggingFace"],
            serde_json::json!({
                "repo": "unsloth/Qwen3.5-9B-GGUF",
                "quantization": "Q4_K_M",
                "revision": "99a1b2185534379e6e8b5ec869da25d3e7b3f73c",
            })
        );
        assert_eq!(
            serde_json::to_value(imported).unwrap()["huggingFace"],
            serde_json::Value::Null
        );
    }

    #[test]
    fn speech_sensitivity_defaults_to_normal_and_keeps_what_is_set() {
        let store = Store::open_in_memory().unwrap();
        store
            .set_setting(sensitivity_key(Source::Them), Some("unknown"))
            .unwrap();
        assert_eq!(
            serde_json::to_value(speech_sensitivity_in(&store).unwrap()).unwrap(),
            serde_json::json!({ "me": "normal", "them": "normal" })
        );

        set_speech_sensitivity_in(&store, Source::Me, Sensitivity::High).unwrap();
        set_speech_sensitivity_in(&store, Source::Them, Sensitivity::Low).unwrap();

        assert_eq!(
            speech_sensitivity_in(&store).unwrap(),
            SpeechSensitivity {
                me: Sensitivity::High,
                them: Sensitivity::Low,
            }
        );
    }

    #[test]
    fn refuses_an_unknown_sensitivity_level_from_the_ui() {
        assert_eq!(
            serde_json::from_value::<Sensitivity>(serde_json::json!("high")).unwrap(),
            Sensitivity::High
        );
        assert!(serde_json::from_value::<Sensitivity>(serde_json::json!("max")).is_err());
        assert_eq!(
            serde_json::from_value::<Source>(serde_json::json!("them")).unwrap(),
            Source::Them
        );
    }

    #[test]
    fn reports_opening_at_login_from_the_macos_status() {
        let off = LaunchAtLogin::from(LoginItem::Off);
        assert_eq!(
            (off.enabled, off.needs_approval, off.available),
            (false, false, true)
        );
        let on = LaunchAtLogin::from(LoginItem::On);
        assert_eq!(
            (on.enabled, on.needs_approval, on.available),
            (true, false, true)
        );
        let pending = LaunchAtLogin::from(LoginItem::NeedsApproval);
        assert_eq!(
            (pending.enabled, pending.needs_approval, pending.available),
            (true, true, true)
        );
        let unavailable = LaunchAtLogin::from(LoginItem::Unavailable);
        assert_eq!((unavailable.enabled, unavailable.available), (false, false));
        assert_eq!(
            serde_json::to_value(pending).unwrap(),
            serde_json::json!({ "enabled": true, "needsApproval": true, "available": true })
        );
    }

    #[test]
    fn sends_the_summary_instructions_in_the_shape_the_ui_reads() {
        let value = serde_json::to_value(SummaryInstructions::with(Some("Mine.".into()))).unwrap();

        assert_eq!(value["default"], DEFAULT_INSTRUCTIONS);
        assert_eq!(value["rules"], READING_RULES);
        assert_eq!(value["custom"], "Mine.");
        assert_eq!(value["maxChars"], 6000);
        assert_eq!(
            serde_json::to_value(SummaryInstructions::with(None)).unwrap()["custom"],
            serde_json::Value::Null
        );
    }

    #[test]
    fn refuses_long_summary_instructions_as_invalid_input() {
        let error = CommandError::from(instructions::SaveError::TooLong);

        assert_eq!(error.kind, ErrorKind::Invalid);
        assert_eq!(
            error.message,
            "summary instructions can be at most 6,000 characters"
        );
    }

    #[test]
    fn keeps_the_model_loaded_five_minutes_until_you_choose_otherwise() {
        let store = Store::open_in_memory().unwrap();
        assert_eq!(
            keep_model_loaded_in(&store).unwrap(),
            KeepLoaded::FiveMinutes
        );

        store
            .set_setting(KEEP_MODEL_LOADED, Some(KeepLoaded::Always.as_setting()))
            .unwrap();

        assert_eq!(keep_model_loaded_in(&store).unwrap(), KeepLoaded::Always);
        assert_eq!(
            serde_json::to_value(KeepLoaded::FifteenMinutes).unwrap(),
            serde_json::json!("fifteenMinutes")
        );
    }

    #[test]
    fn a_call_asks_first_until_you_choose_otherwise() {
        let store = Store::open_in_memory().unwrap();
        assert_eq!(call_start_in(&store).unwrap(), CallStart::Ask);

        store
            .set_setting(CALL_START, Some(CallStart::Record.as_setting()))
            .unwrap();

        assert_eq!(call_start_in(&store).unwrap(), CallStart::Record);
        assert_eq!(
            serde_json::to_value(CallStart::Record).unwrap(),
            serde_json::json!("record")
        );
        assert_eq!(
            serde_json::from_value::<CallStart>(serde_json::json!("ask")).unwrap(),
            CallStart::Ask
        );
    }

    #[test]
    fn names_notification_permission_for_the_page() {
        assert_eq!(
            serde_json::to_value(NotificationPermission::from(
                MacNotificationPermission::NotAsked
            ))
            .unwrap(),
            serde_json::json!("notAsked")
        );
        assert_eq!(
            serde_json::to_value(NotificationPermission::from(
                MacNotificationPermission::Denied
            ))
            .unwrap(),
            serde_json::json!("denied")
        );
    }
}
