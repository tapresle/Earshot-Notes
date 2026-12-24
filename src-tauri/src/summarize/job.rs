use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::run::{Progress, Request, SummaryError, summarize};
use super::title::suggest_title;
use crate::llm::generator::{GenerateError, Generator};
use crate::llm::resident::Resident;
use crate::llm::worker::Stage;
use crate::marks::Mark;
use crate::store::{
    DEFAULT_TITLE, ModelRecord, NewSummary, Store, StoreError, Summary, TranscriptSegment,
};

#[derive(Debug, Clone, PartialEq)]
pub enum SummaryEvent {
    Progress {
        meeting_id: i64,
        stage: Stage,
    },
    Text {
        meeting_id: i64,
        text: String,
    },
    Done {
        meeting_id: i64,
        summary: Summary,
        title: Option<String>,
    },
    Failed {
        meeting_id: i64,
        message: String,
        cancelled: bool,
    },
}

pub struct SummaryJob {
    pub meeting_id: i64,
    pub model: ModelRecord,
    pub title: String,
    pub notes_markdown: String,
    pub segments: Vec<TranscriptSegment>,
    pub marks: Vec<Mark>,
    pub terms: Vec<String>,
    pub instructions: String,
    pub upto_ms: i64,
    pub is_final: bool,
    pub cancel: Arc<AtomicBool>,
}

#[derive(Debug, thiserror::Error)]
enum JobError {
    #[error(transparent)]
    Summary(#[from] SummaryError),
    #[error("couldn't save the summary: {0}")]
    Store(#[from] StoreError),
}

impl From<GenerateError> for JobError {
    fn from(error: GenerateError) -> Self {
        JobError::Summary(error.into())
    }
}

pub fn run(
    store: &Store,
    resident: &mut Resident,
    job: SummaryJob,
    on_event: &dyn Fn(SummaryEvent),
) -> SummaryEvent {
    let meeting_id = job.meeting_id;
    match summarize_and_save(store, resident, job, on_event) {
        Ok((summary, title)) => SummaryEvent::Done {
            meeting_id,
            summary,
            title,
        },
        Err(error) => SummaryEvent::Failed {
            meeting_id,
            cancelled: matches!(
                error,
                JobError::Summary(SummaryError::Generate(GenerateError::Cancelled))
            ),
            message: error.to_string(),
        },
    }
}

fn summarize_and_save(
    store: &Store,
    resident: &mut Resident,
    job: SummaryJob,
    on_event: &dyn Fn(SummaryEvent),
) -> Result<(Summary, Option<String>), JobError> {
    let meeting_id = job.meeting_id;
    if job.cancel.load(Ordering::Relaxed) {
        return Err(GenerateError::Cancelled.into());
    }
    let generator = resident.get(&job.model, || {
        on_event(SummaryEvent::Progress {
            meeting_id,
            stage: Stage::Loading,
        })
    })?;
    if job.cancel.load(Ordering::Relaxed) {
        return Err(GenerateError::Cancelled.into());
    }
    let request = Request {
        title: &job.title,
        notes_markdown: &job.notes_markdown,
        segments: &job.segments,
        marks: &job.marks,
        terms: &job.terms,
        instructions: &job.instructions,
    };
    let body = summarize(
        &mut *generator,
        &request,
        &job.cancel,
        &mut |progress| {
            let stage = match progress {
                Progress::Reading { part, parts } => Stage::Reading { part, parts },
                Progress::Writing => Stage::Writing,
            };
            on_event(SummaryEvent::Progress { meeting_id, stage });
        },
        &mut |text| {
            on_event(SummaryEvent::Text {
                meeting_id,
                text: text.to_owned(),
            })
        },
    )?;
    let summary = store.insert_summary(NewSummary {
        meeting_id,
        upto_ms: job.upto_ms,
        is_final: job.is_final,
        body_markdown: body,
        model_id: job.model.id,
    })?;
    let title = name_untitled(
        store,
        &mut *generator,
        meeting_id,
        &summary.body_markdown,
        &job.cancel,
    );
    Ok((summary, title))
}

fn name_untitled(
    store: &Store,
    generator: &mut dyn Generator,
    meeting_id: i64,
    summary_markdown: &str,
    cancel: &AtomicBool,
) -> Option<String> {
    let named = (|| -> Result<Option<String>, Box<dyn std::error::Error>> {
        if store.get_meeting(meeting_id)?.meeting.title != DEFAULT_TITLE {
            return Ok(None);
        }
        match suggest_title(generator, summary_markdown, cancel)? {
            Some(title) => Ok(store.name_untitled_meeting(meeting_id, &title)?),
            None => Ok(None),
        }
    })();
    named.unwrap_or_else(|error| {
        log::warn!("couldn't name meeting {meeting_id} from its summary: {error}");
        None
    })
}
