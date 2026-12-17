use crate::chunker::Speech;

const WEAK_SPEECH_MS: u64 = 300;
const WEAK_MARGIN: f32 = 1.5;
const PHRASES: &[&str] = &[
    "thank you",
    "thank you very much",
    "thank you so much",
    "thanks",
    "thank you for watching",
    "thanks for watching",
    "thank you for listening",
    "thanks for listening",
    "please subscribe",
    "no",
    "you",
    "bye",
];
const PREFIXES: &[&str] = &["subtitles by"];

pub fn is_phantom(text: &str, speech: Speech) -> bool {
    let weak = speech.ms < WEAK_SPEECH_MS || speech.margin < WEAK_MARGIN;
    weak && is_listed(&normalize(text))
}

fn is_listed(text: &str) -> bool {
    PREFIXES
        .iter()
        .any(|prefix| text == *prefix || text.starts_with(&format!("{prefix} ")))
        || PHRASES.iter().any(|phrase| is_repeated(text, phrase))
}

fn is_repeated(text: &str, phrase: &str) -> bool {
    let words: Vec<&str> = text.split(' ').collect();
    let phrase: Vec<&str> = phrase.split(' ').collect();
    words.len().is_multiple_of(phrase.len())
        && words.chunks(phrase.len()).all(|chunk| chunk == phrase)
}

fn normalize(text: &str) -> String {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests;
