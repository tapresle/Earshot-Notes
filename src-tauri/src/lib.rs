#![deny(clippy::print_stdout, clippy::print_stderr)]

pub mod audio;
pub mod call_detection;
pub mod chat;
pub mod chunker;
pub mod commands;
#[cfg(test)]
mod contract;
#[cfg(test)]
mod deployment_target;
mod events;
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
pub mod voices;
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
use voices::live::LineEmbedder;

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
            voices::job::delete_expired(&store, jiff::Timestamp::now().as_millisecond());

            let bundled_whistle = app.path().resource_dir()?.join(WHISTLE_FILE);
            let candidates = vec![data_dir.join(WHISTLE_FILE), bundled_whistle];
            let names = Arc::new(SpeakerNames::default());
            let voice_model = models::voices::voice_model_path(&data_dir.join("models"));
            let worker =
                spawn_transcription(app, store.clone(), names.clone(), candidates, voice_model);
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
        .invoke_handler(invoke_handler())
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

macro_rules! registered_commands {
    ($($module:ident::$command:ident),* $(,)?) => {
        #[cfg(test)]
        const COMMANDS: &[(&str, &str)] = &[$((stringify!($module), stringify!($command))),*];

        fn invoke_handler() -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
            tauri::generate_handler![$(commands::$module::$command),*]
        }
    };
}

registered_commands![
    meetings::create_meeting,
    meetings::list_meetings,
    meetings::get_meeting,
    meetings::rename_meeting,
    meetings::update_notes,
    meetings::delete_meeting,
    recording::start_recording,
    recording::stop_recording,
    recording::active_recording,
    recordings::keep_audio,
    recordings::set_keep_audio,
    recordings::recordings_size,
    recordings::delete_all_recordings,
    recordings::show_recordings,
    recording::list_transcript,
    summaries::summarize_meeting,
    summaries::cancel_summary,
    summaries::active_summary,
    summaries::latest_summary,
    models::selected_model,
    models::import_model,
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
];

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
    voice_model: PathBuf,
) -> Result<TranscriptionWorker, String> {
    let handle = app.handle().clone();
    let preview_handle = handle.clone();
    let preview_store = store.clone();
    let mut voices = LineEmbedder::new(voice_model);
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
                    if let (Source::Them, Some(segment)) = (job.source, &saved.segment) {
                        voices.on_line(&store, segment.id, &job.samples);
                    }
                    for segment in saved.segment.iter().chain(&saved.updated) {
                        if let Err(error) = handle.emit(events::TRANSCRIPT_SEGMENT, segment) {
                            log::warn!("couldn't send a transcript segment to the UI: {error}");
                        }
                    }
                    if !saved.removed.is_empty() {
                        let removed =
                            serde_json::json!({ "meetingId": meeting_id, "ids": saved.removed });
                        if let Err(error) = handle.emit(events::TRANSCRIPT_REMOVED, removed) {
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
            if let Err(error) = preview_handle.emit(events::TRANSCRIPT_PREVIEW, preview) {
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
                (events::SUMMARY_PROGRESS, payload)
            }
            SummaryEvent::Text { meeting_id, text } => (
                events::SUMMARY_TEXT,
                json!({ "meetingId": meeting_id, "text": text }),
            ),
            SummaryEvent::Done {
                meeting_id,
                summary,
                title,
            } => (
                events::SUMMARY_DONE,
                json!({ "meetingId": meeting_id, "summary": summary, "title": title }),
            ),
            SummaryEvent::Failed {
                meeting_id,
                message,
                cancelled,
            } => (
                events::SUMMARY_FAILED,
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
                (events::CHAT_PROGRESS, payload)
            }
            ChatEvent::Text { meeting_id, text } => (
                events::CHAT_TEXT,
                json!({ "meetingId": meeting_id, "text": text }),
            ),
            ChatEvent::Done {
                meeting_id,
                question,
                answer,
            } => (
                events::CHAT_DONE,
                json!({ "meetingId": meeting_id, "question": question, "answer": answer }),
            ),
            ChatEvent::Failed {
                meeting_id,
                message,
                cancelled,
            } => (
                events::CHAT_FAILED,
                json!({ "meetingId": meeting_id, "message": message, "cancelled": cancelled }),
            ),
        };
        if let Err(error) = chat_handle.emit(name, payload) {
            log::warn!("couldn't send {name} to the UI: {error}");
        }
    };
    ModelWorker::spawn(store, load, on_summary, on_chat)
}
