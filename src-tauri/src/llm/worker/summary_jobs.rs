use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use super::WorkerError;
use crate::store::Store;
use crate::summarize::instructions;
use crate::summarize::job::SummaryJob;

pub(super) fn summary_job(
    store: &Store,
    meeting_id: i64,
    is_final: bool,
) -> Result<SummaryJob, WorkerError> {
    let model = store.selected_model()?.ok_or(WorkerError::NoModel)?;
    let detail = store.get_meeting(meeting_id)?;
    let segments = store.list_segments(meeting_id)?;
    if segments.is_empty() && detail.notes_markdown.trim().is_empty() {
        return Err(WorkerError::NothingToSummarize);
    }
    Ok(SummaryJob {
        meeting_id,
        model,
        title: detail.meeting.title,
        notes_markdown: detail.notes_markdown,
        upto_ms: segments.iter().map(|s| s.end_ms).max().unwrap_or(0),
        segments,
        marks: store.list_marks(meeting_id)?,
        terms: terms(store)?,
        instructions: instructions::in_use(store)?,
        is_final,
        cancel: Arc::new(AtomicBool::new(false)),
    })
}

pub(super) fn stopped_summary_job(
    store: &Store,
    meeting_id: i64,
) -> Result<Option<SummaryJob>, WorkerError> {
    if store.latest_summary(meeting_id)?.is_some() {
        log::debug!("meeting {meeting_id} already has a summary; not summarizing it on stop");
        return Ok(None);
    }
    match summary_job(store, meeting_id, true) {
        Ok(job) => Ok(Some(job)),
        Err(WorkerError::NoModel) => {
            log::info!(
                "not summarizing meeting {meeting_id} on stop: no local AI model is selected"
            );
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

pub(super) fn terms(store: &Store) -> Result<Vec<String>, WorkerError> {
    Ok(store
        .vocabulary()?
        .terms()
        .iter()
        .map(|t| t.term.clone())
        .collect())
}
