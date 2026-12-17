use std::sync::atomic::AtomicBool;

use super::prompt::title_messages;
use crate::llm::generator::{GenerateError, Generator};

const MAX_TITLE_TOKENS: usize = 48;
const MAX_TITLE_CHARS: usize = 120;
const WRAPPERS: &[char] = &[
    '"', '\'', '\u{201C}', '\u{201D}', '\u{2018}', '\u{2019}', '*', '_', '`', '#',
];
const TRAILING_PUNCTUATION: &[char] = &['.', ',', ';', ':', '!'];

pub fn suggest_title(
    generator: &mut dyn Generator,
    summary_markdown: &str,
    cancel: &AtomicBool,
) -> Result<Option<String>, GenerateError> {
    let reply = generator.generate(
        &title_messages(summary_markdown),
        MAX_TITLE_TOKENS,
        cancel,
        &mut |_| {},
    )?;
    Ok(clean_title(&reply))
}

pub fn clean_title(reply: &str) -> Option<String> {
    let line = reply.lines().map(str::trim).find(|l| !l.is_empty())?;
    let line = line.trim_start_matches(|c: char| c.is_whitespace() || "#->*".contains(c));
    let title = truncate(trim_edges(strip_label(line)));
    (!title.is_empty()).then(|| title.to_owned())
}

fn strip_label(line: &str) -> &str {
    match line.get(..6) {
        Some(label) if label.eq_ignore_ascii_case("title:") => &line[6..],
        _ => line,
    }
}

fn trim_edges(mut text: &str) -> &str {
    loop {
        let next = text
            .trim_matches(|c: char| c.is_whitespace() || WRAPPERS.contains(&c))
            .trim_end_matches(TRAILING_PUNCTUATION);
        if next == text {
            return text;
        }
        text = next;
    }
}

fn truncate(title: &str) -> &str {
    let Some((cut, _)) = title.char_indices().nth(MAX_TITLE_CHARS) else {
        return title;
    };
    let head = &title[..cut];
    let head = match head.rfind(char::is_whitespace) {
        Some(space) if space > 0 => &head[..space],
        _ => head,
    };
    trim_edges(head)
}

#[cfg(test)]
mod tests;
