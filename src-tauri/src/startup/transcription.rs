use std::path::PathBuf;
use std::sync::Arc;

use tauri::{App, Emitter};

use crate::events;
use crate::speakers::SpeakerNames;
use crate::store::{NewSegment, Source, Store};
use crate::transcribe::worker::TranscriptionWorker;
use crate::voices::live::LineEmbedder;

pub(crate) fn spawn_transcription(
    app: &App,
    store: Arc<Store>,
    names: Arc<SpeakerNames>,
    whistle_model: PathBuf,
    voice_model: PathBuf,
) -> Result<TranscriptionWorker, String> {
    let handle = app.handle().clone();
    let preview_handle = handle.clone();
    let preview_store = store.clone();
    let mut voices = LineEmbedder::new(voice_model);
    TranscriptionWorker::spawn(
        whistle_model.clone(),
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
    .inspect(|_| log::info!("loaded Whistle from {}", whistle_model.display()))
    .map_err(|error| {
        log::error!(
            "transcription is unavailable: couldn't load Whistle from {}: {error}",
            whistle_model.display()
        );
        error.to_string()
    })
}
