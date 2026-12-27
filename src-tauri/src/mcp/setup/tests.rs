use super::*;

const INSTALLED: &str = "/Applications/Earshot Notes.app/Contents/MacOS/earshot";
const AWKWARD: &str = "/Users/sam/Sam's \"$HOME\" apps/Earshot Notes.app/Contents/MacOS/earshot";

#[test]
fn the_two_values_are_the_program_and_its_argument() {
    let setup = Setup::new(INSTALLED);

    assert_eq!(setup.program, INSTALLED);
    assert_eq!(setup.argument, "mcp");
}

#[test]
fn the_prompt_has_the_path_on_its_own_line_and_names_no_ai_app() {
    let prompt = Setup::new(INSTALLED).prompt;

    assert!(prompt.contains(&format!("\n- Command: {INSTALLED}\n")));
    assert!(prompt.contains("\n- Argument: mcp\n"));
    assert!(prompt.contains("keep all existing servers"));
    assert!(prompt.contains("Don't read any meetings."));
    assert!(!prompt.contains("Let AI apps read your meetings"));
    for app in ["Claude", "Cursor", "Copilot", "ChatGPT", "Codex", "Gemini"] {
        assert!(!prompt.contains(app), "{app}");
    }
}

#[test]
fn the_json_configuration_reads_back_with_any_path() {
    for path in [INSTALLED, AWKWARD] {
        let json: serde_json::Value =
            serde_json::from_str(&Setup::new(path).json_configuration).unwrap();

        assert_eq!(
            json,
            serde_json::json!({ "mcpServers": { "earshot": { "command": path, "args": ["mcp"] } } })
        );
    }
}

#[test]
fn a_shell_reads_the_claude_code_command_as_whole_words() {
    for path in [INSTALLED, AWKWARD] {
        let command = Setup::new(path).claude_code_command;
        let script = format!("claude() {{ printf '%s\\n' \"$@\"; }}\n{command}");

        let output = std::process::Command::new("/bin/zsh")
            .args(["-f", "-c", &script])
            .output()
            .unwrap();

        assert_eq!(
            String::from_utf8(output.stdout).unwrap(),
            format!("mcp\nadd\n--scope\nuser\nearshot\n--\n{path}\nmcp\n")
        );
    }
}

#[test]
fn an_app_that_macos_runs_from_a_temporary_copy_has_no_lasting_path() {
    let temporary = "/private/var/folders/ab/cd/T/AppTranslocation/1234/d/Earshot Notes.app/Contents/MacOS/earshot";

    assert!(runs_from_a_temporary_folder(Path::new(temporary)));
    for lasting in [INSTALLED, AWKWARD] {
        assert!(!runs_from_a_temporary_folder(Path::new(lasting)));
    }
}
