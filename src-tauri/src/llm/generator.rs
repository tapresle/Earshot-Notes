use std::sync::atomic::AtomicBool;

use super::template::{Message, TemplateError};

#[derive(Debug, thiserror::Error)]
pub enum GenerateError {
    #[error("the summary was cancelled")]
    Cancelled,
    #[error("the model's context is too small to summarize this meeting")]
    ContextTooSmall,
    #[error(transparent)]
    Template(#[from] TemplateError),
    #[error("the model failed: {0}")]
    Model(String),
    #[error("{0}")]
    Unusable(String),
}

pub trait Generator {
    fn context_size(&self) -> usize;
    fn prompt_tokens(&mut self, messages: &[Message]) -> Result<usize, GenerateError>;
    fn count_tokens(&mut self, text: &str) -> Result<usize, GenerateError>;
    fn generate(
        &mut self,
        messages: &[Message],
        max_tokens: usize,
        cancel: &AtomicBool,
        on_text: &mut dyn FnMut(&str),
    ) -> Result<String, GenerateError>;
}
