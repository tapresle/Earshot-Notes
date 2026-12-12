#![deny(clippy::print_stdout, clippy::print_stderr)]

pub mod audio;
pub mod call_detection;
pub mod chat;
pub mod chunker;
pub mod commands;
#[cfg(test)]
mod deployment_target;
pub mod export;
pub mod llm;
pub mod models;
pub mod recording;
pub mod recordings;
pub mod speakers;
pub mod store;
pub mod summarize;
pub mod transcribe;
pub mod tray;
pub mod updates;
pub mod vocabulary;
pub mod window;

use std::path::PathBuf;
use std::sync::Arc;

use tauri::{App, Emitter, Manager, RunEvent, WindowEvent};
use tauri_plugin_log::{RotationStrategy, Target, TargetKind, TimezoneStrategy};

use call_detection::CallWatch;
use chat::job::ChatEvent;
use commands::recording::Transcription;
use llm::generator::Generator;
use llm::llama::LlamaGenerator;
use llm::worker::ModelWorker;
use recording::Recorder;
use recordings::Recordings;
use serde_json::json;
use speakers::{MacCallWindows, Poller, SpeakerNames};
use store::{NewSegment, Source, Store};
use summarize::job::SummaryEvent;
use transcribe::worker::TranscriptionWorker;

const DATABASE_FILE: &str = "earshot.db";
const WHISTLE_FILE: &str = "models/whistle.cact";
const RECORDINGS_DIR: &str = "recordings";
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
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                window::hide(window);
            }
        })
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;

            let store = Arc::new(Store::open(&data_dir.join(DATABASE_FILE))?);
            match store.close_interrupted_recordings() {
                Ok(0) => {}
                Ok(n) => log::info!("closed {n} recordings interrupted by the last exit"),
                Err(error) => log::error!("couldn't close interrupted recordings: {error}"),
            }

            let bundled_whistle = app.path().resource_dir()?.join(WHISTLE_FILE);
            let candidates = vec![data_dir.join(WHISTLE_FILE), bundled_whistle];
            let names = Arc::new(SpeakerNames::default());
            let worker = spawn_transcription(app, store.clone(), names.clone(), candidates);
            if let Ok(worker) = &worker {
                match models::transcription::selected_engine(&store, &data_dir.join("models")) {
                    Ok(engine) => worker.preload(&engine),
                    Err(error) => log::error!("couldn't read the transcription model: {error}"),
                }
            }
            let model_worker = spawn_model_worker(app, store.clone());

            app.manage(store);
            app.manage(Arc::new(Recorder::default()));
            app.manage(Arc::new(Recordings::new(data_dir.join(RECORDINGS_DIR))));
            app.manage(Arc::new(Transcription(worker)));
            app.manage(Arc::new(model_worker));
            app.manage(models::manager::Downloads::default());
            app.manage(CallWatch::default());
            watch_speakers(app.handle(), names);

            tray::create(app)?;
            watch_calls_if_on(app.handle());
            if macos_audio::launched_as_login_item() {
                log::info!("opened at login; staying in the menu bar");
                window::hide_dock_icon(app.handle());
            } else {
                window::show(app.handle());
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::meetings::create_meeting,
            commands::meetings::list_meetings,
            commands::meetings::get_meeting,
            commands::meetings::rename_meeting,
            commands::meetings::update_notes,
            commands::meetings::delete_meeting,
            commands::recording::start_recording,
            commands::recording::stop_recording,
            commands::recording::active_recording,
            commands::recordings::keep_audio,
            commands::recordings::set_keep_audio,
            commands::recordings::recordings_size,
            commands::recordings::delete_all_recordings,
            commands::recordings::show_recordings,
            commands::recording::list_transcript,
            commands::summaries::summarize_meeting,
            commands::summaries::cancel_summary,
            commands::summaries::active_summary,
            commands::summaries::latest_summary,
            commands::models::selected_model,
            commands::models::import_model,
            commands::chat::ask_meeting,
            commands::chat::cancel_chat,
            commands::chat::active_chat,
            commands::chat::chat_messages,
            commands::models::available_models,
            commands::models::download_model,
            commands::models::cancel_download,
            commands::export::export_file_name,
            commands::export::export_meeting,
            commands::export::export_meetings,
            commands::transcription::transcription_models,
            commands::transcription::select_transcription_model,
            commands::transcription::download_transcription_model,
            commands::transcription::remove_transcription_model,
            commands::settings::input_devices,
            commands::settings::input_device,
            commands::settings::set_input_device,
            commands::settings::launch_at_login,
            commands::settings::set_launch_at_login,
            commands::settings::speech_sensitivity,
            commands::settings::set_speech_sensitivity,
            commands::settings::installed_models,
            commands::settings::select_model,
            commands::settings::remove_model,
            commands::settings::keep_model_loaded,
            commands::settings::set_keep_model_loaded,
            commands::settings::record_new_meetings,
            commands::settings::set_record_new_meetings,
            commands::settings::record_calls,
            commands::settings::set_record_calls,
            commands::settings::stop_when_call_ends,
            commands::settings::set_stop_when_call_ends,
            commands::settings::call_start,
            commands::settings::set_call_start,
            commands::settings::notification_permission,
            commands::speakers::speaker_naming,
            commands::speakers::set_speaker_naming,
            commands::speakers::call_window_details,
            commands::settings::color_speakers,
            commands::settings::set_color_speakers,
            commands::settings::summarize_on_stop,
            commands::settings::set_summarize_on_stop,
            commands::settings::summary_instructions,
            commands::settings::set_summary_instructions,
            commands::models::open_model_page,
            commands::setup::mic_permission,
            commands::setup::request_mic_permission,
            commands::setup::system_audio_permission,
            commands::setup::request_system_audio_permission,
            commands::setup::open_privacy_settings,
            commands::setup::setup_complete,
            commands::setup::set_setup_complete,
            commands::updates::check_for_update,
            commands::updates::open_release_page,
            commands::vocabulary::vocabulary,
            commands::vocabulary::set_vocabulary,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if let RunEvent::Reopen { .. } = event {
                window::show(app);
            }
            if let RunEvent::Exit = event {
                app.state::<CallWatch>().stop();
                let store = app.state::<Arc<Store>>();
                if let Err(error) = recording::stop_recording(&store, &app.state::<Arc<Recorder>>())
                {
                    log::error!("couldn't stop the recording on exit: {error}");
                }
                if let Ok(worker) = &app.state::<Arc<Transcription>>().0 {
                    worker.shutdown(EXIT_TIMEOUT);
                }
                app.state::<Arc<ModelWorker>>().shutdown(EXIT_TIMEOUT);
            }
        });
}

fn watch_calls_if_on(app: &tauri::AppHandle) {
    if let Err(error) = call_detection::sync(app) {
        log::error!("couldn't watch for calls: {error}");
    }
}

fn watch_speakers(app: &tauri::AppHandle, names: Arc<SpeakerNames>) {
    let settings = app.clone();
    let recorder = app.clone();
    let poller = Poller::new(
        MacCallWindows,
        Box::new(move |call| {
            settings
                .state::<Arc<Store>>()
                .switch(call.setting())
                .inspect_err(|error| {
                    log::debug!("couldn't read the {} speaker setting: {error}", call.name())
                })
                .unwrap_or(false)
        }),
        Box::new(move || {
            let meeting_id = recorder.state::<Arc<Recorder>>().active_meeting()?;
            let offset_ms = recorder
                .state::<Arc<Store>>()
                .recording_offset(meeting_id)
                .ok()?;
            Some((meeting_id, offset_ms))
        }),
    );
    if let Err(error) = poller.spawn(names) {
        log::error!("couldn't start reading speaker names: {error}");
    }
}

fn spawn_transcription(
    app: &App,
    store: Arc<Store>,
    names: Arc<SpeakerNames>,
    candidates: Vec<PathBuf>,
) -> Result<TranscriptionWorker, String> {
    let handle = app.handle().clone();
    let preview_handle = handle.clone();
    let preview_store = store.clone();
    TranscriptionWorker::spawn(
        candidates,
        move |job, transcription| {
            let meeting_id = job.meeting_id;
            let speaker = match job.source {
                Source::Them => names.name_for(meeting_id, job.start_ms, job.end_ms),
                Source::Me => None,
            };
            let saved = store.insert_transcribed_segment(NewSegment {
                meeting_id,
                source: job.source,
                start_ms: job.start_ms,
                end_ms: job.end_ms,
                text: transcription.text,
                language: transcription.language,
                speaker,
            });
            match saved {
                Ok(saved) => {
                    for segment in saved.segment.iter().chain(&saved.updated) {
                        if let Err(error) = handle.emit("transcript:segment", segment) {
                            log::warn!("couldn't send a transcript segment to the UI: {error}");
                        }
                    }
                    if !saved.removed.is_empty() {
                        let removed =
                            serde_json::json!({ "meetingId": meeting_id, "ids": saved.removed });
                        if let Err(error) = handle.emit("transcript:removed", removed) {
                            log::warn!("couldn't tell the UI about removed echoes: {error}");
                        }
                    }
                }
                Err(error) => {
                    log::error!(
                        "couldn't save a transcript segment for meeting {meeting_id}: {error}"
                    )
                }
            }
        },
        move |mut preview| {
            match preview_store.vocabulary() {
                Ok(vocabulary) => preview.text = vocabulary.apply(&preview.text).into_owned(),
                Err(error) => log::warn!("couldn't read the vocabulary for a preview: {error}"),
            }
            if let Err(error) = preview_handle.emit("transcript:preview", preview) {
                log::warn!("couldn't send a transcript preview to the UI: {error}");
            }
        },
    )
    .map(|(worker, loaded)| {
        log::info!("loaded Whistle from {}", loaded.path.display());
        worker
    })
    .map_err(|error| {
        log::error!("transcription is unavailable: {error}");
        error.to_string()
    })
}

fn spawn_model_worker(app: &App, store: Arc<Store>) -> ModelWorker {
    let handle = app.handle().clone();
    let load = Box::new(|model: &store::ModelRecord| {
        LlamaGenerator::load_with_context_limit(
            std::path::Path::new(&model.file_path),
            models::context_limit(&model.sha256),
        )
        .map(|generator| Box::new(generator) as Box<dyn Generator>)
    });
    let chat_handle = handle.clone();
    let on_summary = move |event: SummaryEvent| {
        let (name, payload) = match event {
            SummaryEvent::Progress { meeting_id, stage } => {
                let mut payload = serde_json::to_value(stage).unwrap_or_default();
                payload["meetingId"] = json!(meeting_id);
                ("summary:progress", payload)
            }
            SummaryEvent::Text { meeting_id, text } => (
                "summary:text",
                json!({ "meetingId": meeting_id, "text": text }),
            ),
            SummaryEvent::Done {
                meeting_id,
                summary,
                title,
            } => (
                "summary:done",
                json!({ "meetingId": meeting_id, "summary": summary, "title": title }),
            ),
            SummaryEvent::Failed {
                meeting_id,
                message,
                cancelled,
            } => (
                "summary:failed",
                json!({ "meetingId": meeting_id, "message": message, "cancelled": cancelled }),
            ),
        };
        if let Err(error) = handle.emit(name, payload) {
            log::warn!("couldn't send {name} to the UI: {error}");
        }
    };
    let on_chat = move |event: ChatEvent| {
        let (name, payload) = match event {
            ChatEvent::Progress { meeting_id, stage } => {
                let mut payload = serde_json::to_value(stage).unwrap_or_default();
                payload["meetingId"] = json!(meeting_id);
                ("chat:progress", payload)
            }
            ChatEvent::Text { meeting_id, text } => (
                "chat:text",
                json!({ "meetingId": meeting_id, "text": text }),
            ),
            ChatEvent::Done {
                meeting_id,
                question,
                answer,
            } => (
                "chat:done",
                json!({ "meetingId": meeting_id, "question": question, "answer": answer }),
            ),
            ChatEvent::Failed {
                meeting_id,
                message,
                cancelled,
            } => (
                "chat:failed",
                json!({ "meetingId": meeting_id, "message": message, "cancelled": cancelled }),
            ),
        };
        if let Err(error) = chat_handle.emit(name, payload) {
            log::warn!("couldn't send {name} to the UI: {error}");
        }
    };
    ModelWorker::spawn(store, load, on_summary, on_chat)
}
