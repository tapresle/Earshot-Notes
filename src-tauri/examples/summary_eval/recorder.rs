use std::sync::atomic::AtomicBool;

use earshot_lib::llm::generator::{GenerateError, Generator};
use earshot_lib::llm::llama::LlamaGenerator;
use earshot_lib::llm::template::Message;

pub struct Recorder<'a> {
    pub inner: &'a mut LlamaGenerator,
    pub outputs: Vec<String>,
}

impl Recorder<'_> {
    pub fn outputs_before_the_last(&self) -> String {
        self.outputs[..self.outputs.len() - 1].join("\n")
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
        let reply = self.inner.generate(messages, max_tokens, cancel, on_text)?;
        self.outputs.push(reply.clone());
        Ok(reply)
    }
}
