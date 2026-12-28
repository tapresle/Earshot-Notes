use std::ffi::CString;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::{Engine, Job, Preview, WorkerOptions};
use crate::transcribe::cleanup::clean;
use crate::transcribe::phantom::is_phantom;
use crate::transcribe::whisper::Whisper;
use crate::transcribe::whistle::{Transcription, Whistle, WhistleError};

pub(super) fn load_whistle(model: &Path) -> Result<Whistle, WhistleError> {
    Whistle::load(model).map_err(|error| {
        WhistleError::Load(format!(
            "couldn't load Whistle from {}: {error}",
            model.display()
        ))
    })
}

pub(super) struct Engines {
    whistle: Whistle,
    whisper: Option<(Arc<PathBuf>, Whisper)>,
    failed: Option<Arc<PathBuf>>,
    options: WorkerOptions,
}

impl Engines {
    pub(super) fn new(whistle: Whistle, options: WorkerOptions) -> Self {
        Self {
            whistle,
            whisper: None,
            failed: None,
            options,
        }
    }

    pub(super) fn transcribe(&mut self, job: &mut Job) -> Result<Transcription, String> {
        let samples = std::mem::take(&mut job.samples);
        if let Engine::Whisper(model) = &job.engine {
            if let Some(whisper) = self.whisper(&model.clone()) {
                return whisper
                    .transcribe(&samples)
                    .map(|text| Transcription {
                        text,
                        language: Some("en".into()),
                        ttft_ms: 0.0,
                        decode_tps: 0.0,
                    })
                    .map_err(|error| error.to_string());
            }
            job.engine = Engine::Whistle;
        }
        self.whistle
            .transcribe_with_keywords(&samples, job.keywords.as_deref().map(CString::as_c_str))
            .map_err(|error| error.to_string())
    }

    pub(super) fn preview(&mut self, mut job: Job) -> Option<Preview> {
        let text = match self.transcribe(&mut job).map(cleaned) {
            Ok(t) if is_phantom(&t.text, job.speech) => String::new(),
            Ok(t) => t.text,
            Err(error) => {
                log::debug!(
                    "a preview failed for meeting {} at {} ms: {error}",
                    job.meeting_id,
                    job.start_ms
                );
                return None;
            }
        };
        Some(Preview {
            meeting_id: job.meeting_id,
            source: job.source,
            start_ms: job.start_ms,
            text,
        })
    }

    pub(super) fn preload_whisper(&mut self, model: &Arc<PathBuf>) {
        self.failed = None;
        self.whisper(model);
    }

    fn whisper(&mut self, model: &Arc<PathBuf>) -> Option<&mut Whisper> {
        if self.failed.as_ref() == Some(model) {
            return None;
        }
        if self
            .whisper
            .as_ref()
            .is_some_and(|(loaded, _)| loaded == model)
        {
            return self.whisper.as_mut().map(|(_, whisper)| whisper);
        }
        self.whisper = None;
        match Whisper::load(model, self.options.use_gpu) {
            Ok(whisper) => {
                log::info!("loaded Whisper from {}", model.display());
                self.whisper = Some((model.clone(), whisper));
                self.whisper.as_mut().map(|(_, whisper)| whisper)
            }
            Err(error) => {
                log::error!("transcribing with Whistle instead of Whisper: {error}");
                self.failed = Some(model.clone());
                None
            }
        }
    }

    pub(super) fn unload_whisper(&mut self) {
        self.failed = None;
        if self.whisper.take().is_some() {
            log::info!("unloaded Whisper");
        }
    }
}

pub(super) fn cleaned(transcription: Transcription) -> Transcription {
    Transcription {
        text: clean(&transcription.text),
        ..transcription
    }
}
