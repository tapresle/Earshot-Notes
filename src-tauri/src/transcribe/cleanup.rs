const FILLERS: &[&str] = &[
    "um", "uh", "uhm", "ah", "er", "erm", "hm", "hmm", "mm", "mhm",
];
const JOINERS: [char; 3] = [',', ';', ':'];

pub fn clean(text: &str) -> String {
    let mut kept: Vec<String> = Vec::new();
    let mut sentence_start = true;
    let mut capitalize = false;
    let mut ended_on_filler = false;
    for token in text.split_whitespace() {
        let (core, after) = split_trailing_punctuation(token);
        if is_filler(core) {
            ended_on_filler = true;
            if sentence_start {
                capitalize = true;
            } else if ends_sentence(after) {
                if let Some(last) = kept.last_mut() {
                    trim_joiners(last);
                    last.push_str(after);
                }
                sentence_start = true;
            }
            continue;
        }
        ended_on_filler = false;
        sentence_start = ends_sentence(after);
        kept.push(if std::mem::take(&mut capitalize) {
            capitalize_first(token)
        } else {
            token.to_string()
        });
    }
    if ended_on_filler && let Some(last) = kept.last_mut() {
        trim_joiners(last);
    }
    let cleaned = kept.join(" ");
    if cleaned.chars().any(char::is_alphanumeric) {
        cleaned
    } else {
        String::new()
    }
}

fn is_filler(word: &str) -> bool {
    let word = word.to_lowercase();
    if FILLERS.contains(&word.as_str()) {
        return true;
    }
    let mut collapsed: Vec<char> = word.chars().collect();
    collapsed.dedup();
    let collapsed: String = collapsed.into_iter().collect();
    word.len() > 2 && ["um", "uh", "hm", "m"].contains(&collapsed.as_str())
}

fn split_trailing_punctuation(token: &str) -> (&str, &str) {
    let end = token.trim_end_matches(|c: char| !c.is_alphanumeric()).len();
    let (word, after) = token.split_at(end);
    (
        word.trim_start_matches(|c: char| !c.is_alphanumeric()),
        after,
    )
}

fn ends_sentence(punctuation: &str) -> bool {
    punctuation.contains(['.', '?', '!'])
}

fn trim_joiners(word: &mut String) {
    word.truncate(word.trim_end_matches(JOINERS).len());
}

fn capitalize_first(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests;
