use super::prompt::DEFAULT_INSTRUCTIONS;
use crate::store::settings::SUMMARY_INSTRUCTIONS;
use crate::store::{Store, StoreError};

pub const MAX_CHARS: usize = 6_000;

#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    #[error(
        "summary instructions can be at most {} characters",
        grouped(MAX_CHARS)
    )]
    TooLong,
    #[error(transparent)]
    Store(#[from] StoreError),
}

fn grouped(number: usize) -> String {
    let digits = number.to_string();
    let mut text = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

pub fn custom(store: &Store) -> Result<Option<String>, StoreError> {
    store.setting(SUMMARY_INSTRUCTIONS)
}

pub fn in_use(store: &Store) -> Result<String, StoreError> {
    Ok(custom(store)?.unwrap_or_else(|| DEFAULT_INSTRUCTIONS.to_owned()))
}

fn length(text: &str) -> usize {
    text.trim().chars().count()
}

pub fn save(store: &Store, text: Option<&str>) -> Result<Option<String>, SaveError> {
    let text = text
        .map(str::trim)
        .filter(|text| !text.is_empty() && *text != DEFAULT_INSTRUCTIONS);
    if text.is_some_and(|text| length(text) > MAX_CHARS) {
        return Err(SaveError::TooLong);
    }
    store.set_setting(SUMMARY_INSTRUCTIONS, text)?;
    log::info!(
        "summaries now follow {} instructions",
        if text.is_some() {
            "custom"
        } else {
            "the default"
        }
    );
    Ok(text.map(str::to_owned))
}

#[cfg(test)]
mod tests;
