use minijinja::{Environment, Error, ErrorKind, Value, context};

#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub role: &'static str,
    pub content: String,
}

impl Message {
    pub fn system(content: impl Into<String>) -> Self {
        Self {
            role: "system",
            content: content.into(),
        }
    }

    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: "user",
            content: content.into(),
        }
    }

    pub fn assistant(content: impl Into<String>) -> Self {
        Self {
            role: "assistant",
            content: content.into(),
        }
    }

    fn to_value(&self) -> Value {
        context! { role => self.role, content => self.content.as_str() }
    }
}

#[derive(Debug, thiserror::Error)]
#[error("couldn't format the prompt with the model's chat template: {0}")]
pub struct TemplateError(String);

#[derive(Debug, Clone, Default)]
pub struct SpecialTokens {
    pub bos: String,
    pub eos: String,
}

pub fn render(
    template: &str,
    messages: &[Message],
    tokens: &SpecialTokens,
) -> Result<String, TemplateError> {
    match render_once(template, messages, tokens) {
        Ok(prompt) => Ok(prompt),
        Err(first) if messages.first().is_some_and(|m| m.role == "system") => {
            render_once(template, &merge_system(messages), tokens).map_err(|_| first)
        }
        Err(error) => Err(error),
    }
}

fn render_once(
    template: &str,
    messages: &[Message],
    tokens: &SpecialTokens,
) -> Result<String, TemplateError> {
    let mut env = Environment::new();
    minijinja_contrib::add_to_environment(&mut env);
    env.set_unknown_method_callback(minijinja_contrib::pycompat::unknown_method_callback);
    env.add_function(
        "raise_exception",
        |message: String| -> Result<Value, Error> {
            Err(Error::new(ErrorKind::InvalidOperation, message))
        },
    );
    env.add_template("chat", template)
        .map_err(|e| TemplateError(e.to_string()))?;
    env.get_template("chat")
        .and_then(|t| {
            t.render(context! {
                messages => messages.iter().map(Message::to_value).collect::<Vec<_>>(),
                add_generation_prompt => true,
                enable_thinking => false,
                bos_token => tokens.bos.as_str(),
                eos_token => tokens.eos.as_str(),
            })
        })
        .map_err(|e| TemplateError(e.to_string()))
}

fn merge_system(messages: &[Message]) -> Vec<Message> {
    let (system, rest) = messages.split_first().expect("checked non-empty");
    let mut merged: Vec<Message> = rest.to_vec();
    match merged.iter_mut().find(|m| m.role == "user") {
        Some(user) => user.content = format!("{}\n\n{}", system.content, user.content),
        None => merged.insert(0, Message::user(system.content.clone())),
    }
    merged
}

#[cfg(test)]
mod tests;
