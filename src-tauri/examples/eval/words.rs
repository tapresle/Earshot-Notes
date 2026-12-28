pub fn contains_any(text: &str, alternatives: &str) -> bool {
    let lower = text.to_lowercase();
    alternatives
        .split('|')
        .any(|a| contains_word(&lower, &a.to_lowercase()))
}

fn contains_word(text: &str, word: &str) -> bool {
    let (Some(first), Some(last)) = (word.chars().next(), word.chars().last()) else {
        return false;
    };
    text.match_indices(word).any(|(at, _)| {
        let rest = &text[at + word.len()..];
        let suffixes: &[&str] = if last.is_ascii_digit() {
            &["st", "nd", "rd", "th"]
        } else if last.is_alphabetic() {
            &["s", "es"]
        } else {
            &[]
        };
        starts(&text[..at], first)
            && (ends(rest, last)
                || suffixes.iter().any(|suffix| {
                    rest.strip_prefix(suffix)
                        .is_some_and(|r| ends(r, suffix.chars().last().unwrap()))
                }))
    })
}

fn starts(before: &str, first: char) -> bool {
    let mut chars = before.chars().rev();
    edge(first, chars.next(), chars.next())
}

fn ends(after: &str, last: char) -> bool {
    let mut chars = after.chars();
    edge(last, chars.next(), chars.next())
}

fn edge(own: char, next: Option<char>, beyond: Option<char>) -> bool {
    if !own.is_alphanumeric() {
        return true;
    }
    match next {
        None => true,
        Some(c) if c.is_alphanumeric() => false,
        Some(',' | '.') if own.is_ascii_digit() => !beyond.is_some_and(|c| c.is_ascii_digit()),
        Some(_) => true,
    }
}

#[cfg(test)]
mod tests;
