use super::*;

#[test]
fn finds_single_and_grouped_labels_once_each() {
    let text = "Launch moves to May 4 [S3]. Dana owns it [S3, N1][S7; S8].";

    assert_eq!(cited_labels(text), ["S3", "N1", "S7", "S8"]);
}

#[test]
fn ignores_brackets_that_are_not_citations() {
    let text = "See [the doc] and [x] and [S] and [S1a] and [1] and [s2] and [[S4]] and [S5";

    assert_eq!(cited_labels(text), ["S4"]);
}

#[derive(serde::Deserialize)]
struct Shared {
    text: String,
    groups: Vec<Vec<String>>,
}

#[test]
fn finds_the_groups_the_window_renders() {
    let cases: Vec<Shared> = serde_json::from_str(include_str!(
        "../../../tests/fixtures/shared/citation-groups.json"
    ))
    .unwrap();

    for case in cases {
        let found: Vec<Vec<&str>> = groups(&case.text).into_iter().map(|g| g.labels).collect();
        assert_eq!(found, case.groups, "{:?}", case.text);
    }
}

#[test]
fn ignores_an_unclosed_bracket_far_from_its_end() {
    let text = format!("[{} S1]", "word ".repeat(30));

    assert!(cited_labels(&text).is_empty());
}

#[test]
fn rewrites_labels_and_drops_unknown_ones_with_their_space() {
    let name = |label: &str| match label {
        "S1" => Some("0:05".to_owned()),
        "S2" => Some("0:05".to_owned()),
        "N1" => Some("My notes".to_owned()),
        _ => None,
    };

    assert_eq!(
        rewrite(
            "Ship Friday [S1, N1]. Maybe later [S9]. Agreed [S1, S2].",
            name
        ),
        "Ship Friday [0:05, My notes]. Maybe later. Agreed [0:05]."
    );
}

#[test]
fn handles_text_without_citations_and_non_ascii_text() {
    let name = |_: &str| Some("x".to_owned());

    assert_eq!(rewrite("Café, no sources.", name), "Café, no sources.");
    assert_eq!(rewrite("Café [S1] ✓", name), "Café [x] ✓");
}
