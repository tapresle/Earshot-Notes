use std::collections::BTreeSet;
use std::process::Command;

const WORKFLOW: &str = include_str!("../../.github/workflows/rust.yml");
const TEST_WITHOUT_CONDITION: &str = "gguf_context";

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
fn each_model_test_in_the_rust_workflow_has_its_own_condition() {
    let lines: Vec<&str> = WORKFLOW.lines().map(str::trim).collect();

    for pair in lines.windows(2) {
        for test in tests_that_run(pair[1]).filter(|test| *test != TEST_WITHOUT_CONDITION) {
            assert_eq!(
                pair[0],
                format!("if: needs.changes.outputs.{test} != 'false'")
            );
        }
    }
}
