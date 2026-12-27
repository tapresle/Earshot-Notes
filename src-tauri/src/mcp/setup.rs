use std::path::Path;

use serde::Serialize;
use serde_json::json;

use super::{ARGUMENT, SERVER_NAME};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Setup {
    pub program: String,
    pub argument: &'static str,
    pub prompt: String,
    pub json_configuration: String,
    pub claude_code_command: String,
}

impl Setup {
    pub fn new(program: &str) -> Self {
        Self {
            program: program.to_owned(),
            argument: ARGUMENT,
            prompt: prompt(program),
            json_configuration: json_configuration(program),
            claude_code_command: format!(
                "claude mcp add --scope user {SERVER_NAME} -- {} {ARGUMENT}",
                shell_word(program)
            ),
        }
    }
}

pub fn runs_from_a_temporary_folder(program: &Path) -> bool {
    program
        .components()
        .any(|part| part.as_os_str() == "AppTranslocation")
}

fn prompt(program: &str) -> String {
    format!(
        "Connect the Earshot Notes MCP server to this app, for all my projects.

It is a local server that uses standard input and output (stdio):
- Name: {SERVER_NAME}
- Command: {program}
- Argument: {ARGUMENT}

The command path can contain spaces, so keep it as one value.

Use this app's own command for adding MCP servers if it has one. \
Otherwise, edit its MCP configuration file: keep all existing servers, \
and show me the change before you save it.

Then tell me if I need to restart the app. After that, list the \
Earshot tools to check the connection. Don't read any meetings.
"
    )
}

fn json_configuration(program: &str) -> String {
    let configuration =
        json!({ "mcpServers": { SERVER_NAME: { "command": program, "args": [ARGUMENT] } } });
    format!("{configuration:#}")
}

fn shell_word(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests;
