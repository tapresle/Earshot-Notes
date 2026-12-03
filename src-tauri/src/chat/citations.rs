use std::ops::Range;

const MAX_GROUP_BYTES: usize = 80;

#[derive(Debug, PartialEq)]
struct Group<'a> {
    range: Range<usize>,
    labels: Vec<&'a str>,
}

fn is_label(label: &str) -> bool {
    let mut chars = label.chars();
    matches!(chars.next(), Some('S' | 'N'))
        && !chars.as_str().is_empty()
        && chars.all(|c| c.is_ascii_digit())
}

fn groups(text: &str) -> Vec<Group<'_>> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(offset) = text[from..].find('[') {
        let start = from + offset;
        let rest = &text[start + 1..];
        let Some(len) = rest
            .find(']')
            .filter(|len| *len <= MAX_GROUP_BYTES && !rest[..*len].contains('['))
        else {
            from = start + 1;
            continue;
        };
        let labels: Vec<&str> = rest[..len].split([',', ';']).map(str::trim).collect();
        let end = start + 1 + len + 1;
        if labels.iter().all(|l| is_label(l)) {
            found.push(Group {
                range: start..end,
                labels,
            });
        }
        from = end;
    }
    found
}

pub fn cited_labels(text: &str) -> Vec<String> {
    let mut labels: Vec<String> = Vec::new();
    for label in groups(text).into_iter().flat_map(|g| g.labels) {
        if !labels.iter().any(|l| l == label) {
            labels.push(label.to_owned());
        }
    }
    labels
}

pub fn rewrite(text: &str, name: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    for group in groups(text) {
        let mut shown: Vec<String> = Vec::new();
        for label in group.labels {
            if let Some(n) = name(label).filter(|n| !shown.contains(n)) {
                shown.push(n);
            }
        }
        out.push_str(&text[copied..group.range.start]);
        if shown.is_empty() {
            let trimmed = out.trim_end_matches(' ').len();
            out.truncate(trimmed);
        } else {
            out.push('[');
            out.push_str(&shown.join(", "));
            out.push(']');
        }
        copied = group.range.end;
    }
    out.push_str(&text[copied..]);
    out
}

#[cfg(test)]
mod tests {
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
            "../../tests/fixtures/shared/citation-groups.json"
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
}
