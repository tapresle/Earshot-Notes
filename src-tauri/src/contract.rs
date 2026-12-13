use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::json;

const CONTRACT_FILE: &str = "ipc-contract.json";
const UPDATE_VARIABLE: &str = "EARSHOT_UPDATE_CONTRACT";
const INJECTED_TYPES: &[&str] = &["State", "AppHandle", "Window", "WebviewWindow", "Webview"];

fn manifest_path(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("couldn't read {}: {error}", path.display()))
}

fn camel_case(name: &str) -> String {
    let mut words = name.split('_').filter(|word| !word.is_empty());
    let mut camel = words.next().unwrap_or_default().to_owned();
    for word in words {
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            camel.extend(first.to_uppercase());
            camel.push_str(chars.as_str());
        }
    }
    camel
}

fn is_identifier(text: &str) -> bool {
    let mut chars = text.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_lowercase() || first == '_')
        && chars.all(|char| char.is_ascii_lowercase() || char.is_ascii_digit() || char == '_')
}

fn parameter_list<'a>(source: &'a str, location: &str) -> &'a str {
    let mut depth = 0usize;
    for (index, char) in source.char_indices() {
        match char {
            '(' => depth += 1,
            ')' if depth == 0 => return &source[..index],
            ')' => depth -= 1,
            _ => {}
        }
    }
    panic!("{location}: the parameter list has no closing parenthesis")
}

fn split_parameters(list: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut start = 0;
    let mut previous = ' ';
    for (index, char) in list.char_indices() {
        match char {
            '(' | '[' | '<' => depth += 1,
            '>' if previous == '-' => {}
            ')' | ']' | '>' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(&list[start..index]);
                start = index + 1;
            }
            _ => {}
        }
        previous = char;
    }
    parts.push(&list[start..]);
    parts
        .into_iter()
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect()
}

fn is_injected(parameter_type: &str) -> bool {
    let bare = parameter_type
        .trim_start_matches('&')
        .trim_start()
        .trim_start_matches("tauri::");
    let name = bare.split(['<', ' ']).next().unwrap_or_default();
    INJECTED_TYPES.contains(&name)
}

fn command_arguments(source: &str, module: &str, command: &str) -> Vec<String> {
    let location = format!("src/commands/{module}.rs: {command}");
    let (start, open) = [
        format!("pub fn {command}("),
        format!("pub async fn {command}("),
    ]
    .iter()
    .find_map(|signature| {
        source
            .find(signature.as_str())
            .map(|start| (start, start + signature.len()))
    })
    .unwrap_or_else(|| panic!("{location}: no `pub fn {command}(` or `pub async fn {command}(`"));
    assert!(
        source[..start].trim_end().ends_with("#[tauri::command]"),
        "{location}: the line before the function must be exactly #[tauri::command], \
         because options such as rename_all change the argument names the UI sends"
    );
    split_parameters(parameter_list(&source[open..], &location))
        .into_iter()
        .filter_map(|parameter| {
            let (name, parameter_type) = parameter
                .split_once(':')
                .unwrap_or_else(|| panic!("{location}: can't read the parameter `{parameter}`"));
            let name = name.trim().trim_start_matches("mut ").trim();
            assert!(
                is_identifier(name),
                "{location}: can't read the parameter name `{name}`"
            );
            (!is_injected(parameter_type.trim())).then(|| camel_case(name))
        })
        .collect()
}

fn contract() -> String {
    let mut sources = BTreeMap::new();
    let mut commands = BTreeMap::new();
    for &(module, command) in crate::COMMANDS {
        let source = sources
            .entry(module)
            .or_insert_with(|| read(&manifest_path(&format!("src/commands/{module}.rs"))));
        let arguments = command_arguments(source, module, command);
        assert!(
            commands.insert(command, arguments).is_none(),
            "{command} is registered twice"
        );
    }
    let mut events = crate::events::ALL.to_vec();
    events.sort_unstable();
    let before = events.len();
    events.dedup();
    assert_eq!(before, events.len(), "an event name is listed twice");
    let mut text = serde_json::to_string_pretty(&json!({
        "commands": commands,
        "events": events,
    }))
    .expect("the contract is plain JSON");
    text.push('\n');
    text
}

fn rust_files(dir: &Path, files: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(dir)
        .unwrap_or_else(|error| panic!("couldn't list {}: {error}", dir.display()));
    for entry in entries {
        let path = entry.expect("a directory entry").path();
        if path.is_dir() {
            rust_files(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
}

#[test]
fn every_event_is_emitted_by_a_name_from_the_events_module() {
    let mut files = Vec::new();
    rust_files(&manifest_path("src"), &mut files);
    let literal_emits: Vec<String> = files
        .iter()
        .flat_map(|path| {
            let source = read(path);
            source
                .match_indices(concat!(".emit", "("))
                .filter(|(index, call)| source[index + call.len()..].trim_start().starts_with('"'))
                .map(|_| path.display().to_string())
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(
        literal_emits.is_empty(),
        "emit an event with a constant from src/events.rs, not a string literal, \
         so {CONTRACT_FILE} lists it: {literal_emits:?}"
    );
}

#[test]
fn the_contract_file_matches_the_registered_commands_and_events() {
    let path = manifest_path(CONTRACT_FILE);
    let generated = contract();
    if std::env::var(UPDATE_VARIABLE).as_deref() == Ok("1") {
        std::fs::write(&path, &generated)
            .unwrap_or_else(|error| panic!("couldn't write {}: {error}", path.display()));
        return;
    }
    let saved = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        saved == generated,
        "src-tauri/{CONTRACT_FILE} is out of date. Run `{UPDATE_VARIABLE}=1 cargo test contract` \
         in src-tauri/, update src/lib/api.ts to match, and commit both.\n\nExpected:\n{generated}"
    );
}

#[test]
fn reads_the_arguments_the_ui_sends() {
    let source = "#[tauri::command]\n\
                  pub async fn rename(\n    \
                      store: State<'_, Arc<Store>>,\n    \
                      app: tauri::AppHandle,\n    \
                      window: Window,\n    \
                      meeting_id: i64,\n    \
                      mut new_title: Option<String>,\n    \
                      pairs: Vec<(String, u8)>,\n\
                  ) -> CommandResult<()> {\n}\n";

    assert_eq!(
        command_arguments(source, "meetings", "rename"),
        ["meetingId", "newTitle", "pairs"]
    );
}

#[test]
#[should_panic(expected = "exactly #[tauri::command]")]
fn refuses_a_command_with_options() {
    let source =
        "#[tauri::command(rename_all = \"snake_case\")]\npub fn rename(meeting_id: i64) {}\n";

    command_arguments(source, "meetings", "rename");
}

#[test]
#[should_panic(expected = "no `pub fn missing(`")]
fn refuses_a_command_it_cannot_find() {
    command_arguments("pub fn other() {}", "meetings", "missing");
}
