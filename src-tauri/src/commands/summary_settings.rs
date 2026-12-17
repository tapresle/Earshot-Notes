use std::sync::Arc;

use serde::Serialize;
use tauri::State;

use super::{CommandError, CommandResult, ErrorKind, blocking};
use crate::store::Store;
use crate::store::settings::SUMMARIZE_ON_STOP;
use crate::summarize::instructions;
use crate::summarize::prompt::{DEFAULT_INSTRUCTIONS, READING_RULES};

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

#[cfg(test)]
mod tests;
