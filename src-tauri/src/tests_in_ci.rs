use std::collections::BTreeSet;
use std::process::Command;

const WORKFLOW: &str = include_str!("../../.github/workflows/rust.yml");
const TESTS_WITHOUT_CONDITION: [&str; 2] = ["gguf_context", "mcp"];
const ALWAYS_RUN: [&str; 3] = [
    "- run: cargo test --workspace --lib --bins --test gguf_context --test mcp",
    "- run: cargo test --workspace --doc",
    "- run: cargo test --workspace --example summary_eval --example chat_eval",
];

fn cargo_test_targets() -> BTreeSet<String> {
    let output = Command::new(env!("CARGO"))
        .args([
            "metadata",
            "--no-deps",
            "--offline",
            "--format-version",
            "1",
        ])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap();
    assert!(output.status.success(), "cargo metadata failed");
    let metadata: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();

    metadata["packages"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|package| package["targets"].as_array().unwrap())
        .filter(|target| target["kind"][0] == "test")
        .map(|target| target["name"].as_str().unwrap().to_owned())
        .collect()
}

fn workflow_lines() -> Vec<&'static str> {
    WORKFLOW.lines().map(str::trim).collect()
}

fn tests_that_run(line: &str) -> impl Iterator<Item = &str> {
    line.split("--test ")
        .skip(1)
        .filter_map(|rest| rest.split_whitespace().next())
}

#[test]
fn the_rust_workflow_runs_every_integration_test() {
    let in_workflow: BTreeSet<String> = WORKFLOW
        .lines()
        .flat_map(tests_that_run)
        .map(str::to_owned)
        .collect();

    assert_eq!(in_workflow, cargo_test_targets());
}

#[test]
fn the_rust_workflow_always_runs_the_other_tests() {
    let lines = workflow_lines();

    for step in ALWAYS_RUN {
        let position = lines.iter().position(|line| *line == step);
        let next = position.and_then(|index| lines.get(index + 1));
        assert!(
            next.is_some_and(|line| line.starts_with("- ")),
            "missing, or followed by a condition: {step}"
        );
    }
}

#[test]
fn each_model_test_in_the_rust_workflow_has_its_own_condition() {
    let lines = workflow_lines();

    for test in cargo_test_targets() {
        if TESTS_WITHOUT_CONDITION.contains(&test.as_str()) {
            continue;
        }
        let output = format!("{test}: ${{{{ steps.changes.outputs.{test} }}}}");
        let condition = format!("if: needs.changes.outputs.{test} != 'false'");
        let command = format!("run: cargo test --workspace --test {test}");

        assert!(lines.contains(&output.as_str()), "missing: {output}");
        assert!(
            lines
                .windows(2)
                .any(|pair| pair == [condition.as_str(), command.as_str()]),
            "missing: {condition}, then {command}"
        );
    }
}
