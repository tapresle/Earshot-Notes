use std::sync::Arc;

use serde::Serialize;
use tauri::State;

use super::{CommandError, CommandResult, ErrorKind, blocking};
use crate::store::Store;
use crate::vocabulary::{Term, Vocabulary, VocabularyError};

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedVocabulary {
    terms: Vec<Term>,
    updated: usize,
}

impl From<VocabularyError> for CommandError {
    fn from(error: VocabularyError) -> Self {
        Self {
            kind: ErrorKind::Invalid,
            message: error.to_string(),
        }
    }
}

#[tauri::command]
pub async fn vocabulary(store: State<'_, Arc<Store>>) -> CommandResult<Vec<Term>> {
    let store = Arc::clone(&store);
    blocking(move || Ok(store.vocabulary()?.terms().to_vec())).await
}

#[tauri::command]
pub async fn set_vocabulary(
    store: State<'_, Arc<Store>>,
    terms: Vec<Term>,
) -> CommandResult<SavedVocabulary> {
    let store = Arc::clone(&store);
    blocking(move || save(&store, terms)).await
}

fn save(store: &Store, terms: Vec<Term>) -> CommandResult<SavedVocabulary> {
    let vocabulary = Vocabulary::new(terms)?;
    let updated = store.set_vocabulary(&vocabulary)?;
    log::info!(
        "saved {} vocabulary terms; corrected {updated} transcript segments",
        vocabulary.terms().len()
    );
    Ok(SavedVocabulary {
        terms: vocabulary.terms().to_vec(),
        updated,
    })
}

#[cfg(test)]
mod tests;
