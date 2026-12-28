use std::sync::atomic::AtomicBool;

use earshot_lib::llm::generator::{GenerateError, Generator};
use earshot_lib::llm::llama::LlamaGenerator;
use earshot_lib::llm::template::Message;

pub struct Recorder<'a> {
    pub inner: &'a mut LlamaGenerator,
    pub last: Vec<Message>,
}

impl Recorder<'_> {
    pub fn sources_sent(&self) -> usize {
        self.last.last().map_or(0, |message| {
            message
                .content
                .lines()
                .filter(|l| l.starts_with("[S") || l.starts_with("[N"))
                .count()
        })
    }
}

impl Generator for Recorder<'_> {
    fn context_size(&self) -> usize {
        self.inner.context_size()
    }

    fn prompt_tokens(&mut self, messages: &[Message]) -> Result<usize, GenerateError> {
        self.inner.prompt_tokens(messages)
    }

    fn count_tokens(&mut self, text: &str) -> Result<usize, GenerateError> {
        self.inner.count_tokens(text)
    }

    fn generate(
        &mut self,
        messages: &[Message],
        max_tokens: usize,
        cancel: &AtomicBool,
        on_text: &mut dyn FnMut(&str),
    ) -> Result<String, GenerateError> {
        self.last = messages.to_vec();
        self.inner.generate(messages, max_tokens, cancel, on_text)
    }
}
