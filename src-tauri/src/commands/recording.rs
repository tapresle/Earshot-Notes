use std::sync::Arc;

use tauri::{AppHandle, Emitter, Manager, State};

use super::models::models_dir;
use super::{CommandResult, blocking};
use crate::audio::{Capture, mic, system};
use crate::llm::worker::ModelWorker;
use crate::models::transcription;
use crate::recording::{self, CaptureStarter, IssueSink, Recorder, SourceProblem, StartReport};
use crate::recordings::Recordings;
use crate::store::settings::{INPUT_DEVICE, SUMMARIZE_ON_STOP};
use crate::store::{Source, Store, TranscriptSegment};
use crate::transcribe::worker::TranscriptionWorker;
use crate::tray;

/// The transcription worker, or why it couldn't start.
pub struct Transcription(pub Result<TranscriptionWorker, String>);

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct RecordingIssue {
    meeting_id: i64,
    #[serde(flatten)]
    problem: SourceProblem,
}

/// Starts recording the microphone ("me") and system audio ("them"). Runs off
/// the main thread because the microphone permission prompt blocks until answered.
/// Sent as `recording:changed` whenever a recording starts or stops, from the
/// window or the menu bar, so every view shows the same state.
#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct RecordingChanged {
    meeting_id: Option<i64>,
}

/// Starts recording the microphone ("me") and system audio ("them") for a
/// meeting, then tells the UI and the menu bar. Blocks until any permission
/// prompt is answered, so never call it on the main thread.
pub(crate) fn start(app: &AppHandle, meeting_id: i64) -> CommandResult<StartReport> {
    let store = app.state::<Arc<Store>>();
    let transcription = app.state::<Arc<Transcription>>();
    let issues = app.clone();
    let on_issue: IssueSink = Arc::new(move |meeting_id, problem| {
        if let Err(error) = issues.emit(
            "recording:issue",
            RecordingIssue {
                meeting_id,
                problem,
            },
        ) {
            log::warn!("couldn't send a recording issue to the UI: {error}");
        }
    });
    let preferred_mic = store.setting(INPUT_DEVICE)?;
    let engine = transcription::selected_engine(&store, &models_dir(app)?)?;
    let sources: Vec<(Source, CaptureStarter)> = vec![
        (
            Source::Me,
            Box::new(move |frames, on_error| {
                mic::start(frames, on_error, preferred_mic)
                    .map(|(c, f)| (Box::new(c) as Box<dyn Capture>, f))
            }),
        ),
        (
            Source::Them,
            Box::new(|frames, on_error| {
                system::start(frames, on_error).map(|(c, f)| (Box::new(c) as Box<dyn Capture>, f))
            }),
        ),
    ];
    let report = recording::start_recording(
        &store,
        &app.state::<Arc<Recorder>>(),
        transcription
            .0
            .as_ref()
            .map(|worker| (worker, engine))
            .map_err(String::as_str),
        meeting_id,
        sources,
        on_issue,
        &app.state::<Arc<Recordings>>(),
    )?;
    let missing = report.unavailable.clone();
    announce(app, Some(meeting_id), tray::Status::Recording { missing });
    Ok(report)
}

/// Stops the active recording and tells the UI and the menu bar. Waits for
/// the audio pipelines to finish, so never call it on the main thread.
pub(crate) fn stop(app: &AppHandle) -> CommandResult<Option<i64>> {
    let store = app.state::<Arc<Store>>();
    let stopped = recording::stop_recording(&store, &app.state::<Arc<Recorder>>())?;
    stopped_recording(app, &store, stopped);
    Ok(stopped)
}

/// Stops the recording only if it belongs to `meeting_id`, so a call that
/// ends never stops a recording you started since. See [`stop`].
pub(crate) fn stop_meeting(app: &AppHandle, meeting_id: i64) -> CommandResult<Option<i64>> {
    let store = app.state::<Arc<Store>>();
    let stopped = recording::stop_recording_of(&store, &app.state::<Arc<Recorder>>(), meeting_id)?;
    stopped_recording(app, &store, stopped);
    Ok(stopped)
}

/// Creates a meeting with this title and records it. A meeting that couldn't
/// start recording is deleted again, so a failed attempt leaves nothing behind.
/// Blocks like [`start`].
pub(crate) fn record_new_meeting(app: &AppHandle, title: &str) -> Result<i64, String> {
    let store = app.state::<Arc<Store>>();
    let meeting = store.create_meeting(title).map_err(|e| e.to_string())?;
    if let Err(error) = start(app, meeting.id) {
        if let Err(cleanup) = store.delete_meeting(meeting.id) {
            log::warn!("couldn't delete the meeting that failed to record: {cleanup}");
        }
        return Err(error.message);
    }
    Ok(meeting.id)
}

/// Tells the UI and the menu bar a recording stopped, and summarizes it if
/// that setting is on.
fn stopped_recording(app: &AppHandle, store: &Store, stopped: Option<i64>) {
    if let Some(meeting_id) = stopped {
        announce(app, None, tray::Status::Idle);
        summarize_when_transcribed(app, store, meeting_id);
    }
}

/// With **Summarize a meeting when I stop recording** on, summarizes the
/// meeting once the segments the stop flushed are transcribed and saved, so
/// the summary covers the whole transcript (#142). Quitting stops the
/// recording without coming through here.
fn summarize_when_transcribed(app: &AppHandle, store: &Store, meeting_id: i64) {
    match store.switch(SUMMARIZE_ON_STOP) {
        Ok(true) => {}
        Ok(false) => return,
        Err(error) => {
            log::error!("couldn't read whether to summarize meeting {meeting_id} on stop: {error}");
            return;
        }
    }
    let worker = Arc::clone(&app.state::<Arc<ModelWorker>>());
    let summarize = {
        let worker = Arc::clone(&worker);
        move || worker.summarize_stopped(meeting_id)
    };
    // Without a transcription worker, nothing is left to transcribe.
    let queued = match &app.state::<Arc<Transcription>>().0 {
        Ok(transcription) => transcription.after_queued(summarize).is_ok(),
        Err(_) => false,
    };
    if !queued {
        worker.summarize_stopped(meeting_id);
    }
}

fn announce(app: &AppHandle, meeting_id: Option<i64>, status: tray::Status) {
    if let Err(error) = app.emit("recording:changed", RecordingChanged { meeting_id }) {
        log::warn!("couldn't send the recording state to the UI: {error}");
    }
    tray::show_status(app, status);
}

/// Starts recording a meeting. See [`start`].
#[tauri::command]
pub async fn start_recording(app: AppHandle, meeting_id: i64) -> CommandResult<StartReport> {
    blocking(move || start(&app, meeting_id)).await
}

/// Stops the recording. See [`stop`].
#[tauri::command]
pub async fn stop_recording(app: AppHandle) -> CommandResult<Option<i64>> {
    blocking(move || stop(&app)).await
}

#[tauri::command]
pub fn active_recording(recorder: State<'_, Arc<Recorder>>) -> Option<i64> {
    recorder.active_meeting()
}

#[tauri::command]
pub async fn list_transcript(
    store: State<'_, Arc<Store>>,
    meeting_id: i64,
) -> CommandResult<Vec<TranscriptSegment>> {
    let store = Arc::clone(&store);
    blocking(move || Ok(store.list_segments(meeting_id)?)).await
}
