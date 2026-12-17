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
mod tests;
