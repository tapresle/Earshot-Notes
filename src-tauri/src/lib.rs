#![deny(clippy::print_stdout, clippy::print_stderr)]

pub mod audio;
pub mod call_detection;
pub mod chat;
pub mod chunker;
pub mod commands;
#[cfg(test)]
mod contract;
pub mod corrections;
#[cfg(test)]
mod deployment_target;
mod events;
pub mod export;
pub mod llm;
pub mod marks;
pub mod mcp;
pub mod models;
pub mod overlay;
pub mod recording;
pub mod recordings;
pub mod speakers;
mod startup;
pub mod store;
pub mod summarize;
#[cfg(test)]
mod tests_in_ci;
pub mod transcribe;
pub mod tray;
pub mod updates;
pub mod vault;
pub mod vocabulary;
pub mod voices;
pub mod window;

use std::sync::Arc;

use tauri::{Manager, RunEvent, WindowEvent};
use tauri_plugin_log::{RotationStrategy, Target, TargetKind, TimezoneStrategy};

use call_detection::CallWatch;
use commands::recording::Transcription;
use llm::worker::ModelWorker;
use recording::Recorder;
use store::Store;
use vault::place::Place;
use vault::state::Vault;

const EXIT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(3);
const MAX_LOG_BYTES: u128 = 1_000_000;

fn logger() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri_plugin_log::Builder::new()
        .clear_targets()
        .targets([
            Target::new(TargetKind::Stderr),
            Target::new(TargetKind::LogDir { file_name: None }),
        ])
        .level(log::LevelFilter::Warn)
        .level_for(
            "earshot_lib",
            if cfg!(debug_assertions) {
                log::LevelFilter::Debug
            } else {
                log::LevelFilter::Info
            },
        )
        .max_file_size(MAX_LOG_BYTES)
        .rotation_strategy(RotationStrategy::KeepOne)
        .timezone_strategy(TimezoneStrategy::UseLocal)
        .build()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(logger())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_nspanel::init())
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { api, .. } if window.label() == window::MAIN => {
                api.prevent_close();
                window::hide(window);
            }
            WindowEvent::CloseRequested { api, .. } if window.label() == overlay::LABEL => {
                api.prevent_close();
            }
            WindowEvent::Moved(_) if window.label() == overlay::LABEL => overlay::moved(window),
            _ => {}
        })
        .setup(|app| {
            let installed_dir = app.path().app_data_dir()?;
            let place = Place::new(&installed_dir, macos_audio::keychain_group());
            app.manage(Arc::new(Vault::new(place)));
            tray::create(app)?;
            let opened_at_login = macos_audio::launched_as_login_item();
            app.manage(startup::OpenedAtLogin(opened_at_login));
            if opened_at_login {
                log::info!("opened at login; staying in the menu bar");
                window::hide_dock_icon(app.handle());
            } else {
                window::show(app.handle());
            }
            startup::open_meetings(app.handle());
            Ok(())
        })
        .invoke_handler(invoke_handler())
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if let RunEvent::Reopen { .. } = event {
                window::show(app);
            }
            if let RunEvent::Exit = event {
                stop_everything(app);
            }
        });
}

fn stop_everything(app: &tauri::AppHandle) {
    if !app.state::<Arc<Vault>>().is_ready() {
        return;
    }
    app.state::<CallWatch>().stop();
    let store = app.state::<Arc<Store>>();
    if let Err(error) = recording::stop_recording(&store, &app.state::<Arc<Recorder>>()) {
        log::error!("couldn't stop the recording on exit: {error}");
    }
    if let Ok(worker) = &app.state::<Arc<Transcription>>().0 {
        worker.shutdown(EXIT_TIMEOUT);
    }
    app.state::<Arc<ModelWorker>>().shutdown(EXIT_TIMEOUT);
}

const COMMANDS_BEFORE_MEETINGS_OPEN: &[&str] = &[
    "vault_status",
    "open_vault",
    "unlock_vault",
    "set_vault_aside",
];

fn may_run(command: &str, meetings_are_open: bool) -> bool {
    meetings_are_open || COMMANDS_BEFORE_MEETINGS_OPEN.contains(&command)
}

fn invoke_handler() -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    let handler = registered_handler();
    move |invoke| {
        let is_open = invoke
            .message
            .webview_ref()
            .state::<Arc<Vault>>()
            .is_ready();
        if may_run(invoke.message.command(), is_open) {
            return handler(invoke);
        }
        invoke.resolver.reject(commands::meetings_are_not_open());
        true
    }
}

macro_rules! registered_commands {
    ($($module:ident::$command:ident),* $(,)?) => {
        #[cfg(test)]
        const COMMANDS: &[(&str, &str)] = &[$((stringify!($module), stringify!($command))),*];

        fn registered_handler() -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
            tauri::generate_handler![$(commands::$module::$command),*]
        }
    };
}

registered_commands![
    meetings::create_meeting,
    meetings::list_meetings,
    meetings::meeting_matches,
    meetings::get_meeting,
    meetings::rename_meeting,
    meetings::update_notes,
    meetings::delete_meeting,
    recording::start_recording,
    recording::stop_recording,
    recording::active_recording,
    recording::set_recording_muted,
    recording::recording_muted,
    recordings::keep_audio,
    recordings::set_keep_audio,
    recordings::recordings_size,
    recordings::delete_all_recordings,
    recordings::show_recordings,
    recording::list_transcript,
    corrections::edit_transcript_line,
    corrections::restore_transcript_line,
    corrections::add_mishearing,
    marks::mark_moment,
    marks::list_marks,
    marks::remove_mark,
    marks::remove_marks,
    summaries::summarize_meeting,
    summaries::cancel_summary,
    summaries::active_summary,
    summaries::latest_summary,
    summaries::edit_summary,
    summaries::restore_previous_summary,
    models::selected_model,
    models::import_model,
    models::cancel_import,
    chat::ask_meeting,
    chat::cancel_chat,
    chat::active_chat,
    chat::chat_messages,
    models::available_models,
    models::download_model,
    models::cancel_download,
    export::export_meeting,
    export::export_meetings,
    transcription::transcription_models,
    transcription::select_transcription_model,
    transcription::download_transcription_model,
    voices::voice_model_status,
    voices::download_voice_model,
    voices::group_speakers,
    voices::set_group_speakers,
    voices::rename_speaker,
    transcription::remove_transcription_model,
    settings::input_devices,
    settings::input_device,
    settings::set_input_device,
    settings::launch_at_login,
    settings::set_launch_at_login,
    settings::speech_sensitivity,
    settings::set_speech_sensitivity,
    model_settings::installed_models,
    model_settings::select_model,
    model_settings::remove_model,
    model_settings::keep_model_loaded,
    model_settings::set_keep_model_loaded,
    settings::record_new_meetings,
    settings::set_record_new_meetings,
    call_settings::record_calls,
    call_settings::set_record_calls,
    call_settings::stop_when_call_ends,
    call_settings::set_stop_when_call_ends,
    call_settings::call_start,
    call_settings::set_call_start,
    call_settings::notification_permission,
    speakers::speaker_naming,
    speakers::set_speaker_naming,
    speakers::call_window_details,
    settings::color_speakers,
    settings::set_color_speakers,
    overlay::recording_overlay,
    overlay::set_recording_overlay,
    overlay::show_main_window,
    overlay::stop_recording_from_overlay,
    summary_settings::summarize_on_stop,
    summary_settings::set_summarize_on_stop,
    summary_settings::summary_instructions,
    summary_settings::set_summary_instructions,
    models::open_model_page,
    setup::mic_permission,
    setup::request_mic_permission,
    setup::system_audio_permission,
    setup::request_system_audio_permission,
    setup::open_privacy_settings,
    setup::setup_complete,
    setup::set_setup_complete,
    updates::check_for_update,
    updates::open_release_page,
    vocabulary::vocabulary,
    vocabulary::set_vocabulary,
    vault::vault_status,
    vault::open_vault,
    vault::unlock_vault,
    vault::set_vault_aside,
    vault::recovery_key_to_save,
    vault::confirm_recovery_key_saved,
    vault::show_recovery_key,
    vault::locked_meetings,
    vault::restore_locked_meetings,
    vault::delete_locked_meetings,
    ai_access::ai_access,
    ai_access::set_ai_access,
];

#[cfg(test)]
mod tests;
