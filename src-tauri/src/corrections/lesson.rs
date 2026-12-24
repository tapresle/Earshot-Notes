use std::iter::zip;

use crate::vocabulary::{Term, Vocabulary};

const MAX_WORDS: usize = 4;

#[derive(Debug, PartialEq)]
pub struct Lesson {
    pub term: String,
    pub heard_as: String,
}

pub fn lesson(previous: &str, heard: &str, edited: &str) -> Option<Lesson> {
    let previous = single_spaced(previous);
    let (replaced, replacement) = changed_run(&previous, edited)?;
    if !is_short(&replaced) || !is_short(&replacement) || share_a_word(&replaced, &replacement) {
        return None;
    }
    let lesson = Lesson {
        term: replacement.concat().trim().to_owned(),
        heard_as: replaced.concat().trim().to_owned(),
    };
    let rule = Vocabulary::new(vec![Term {
        term: lesson.term.clone(),
        heard_as: vec![lesson.heard_as.clone()],
    }])
    .ok()?;
    let makes_the_edit = rule.apply(&previous) == edited;
    let was_heard = rule.apply(heard) != heard;
    (makes_the_edit && was_heard).then_some(lesson)
}

fn single_spaced(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn changed_run<'a>(before: &'a str, after: &'a str) -> Option<(Vec<&'a str>, Vec<&'a str>)> {
    let (before, after) = (tokens(before), tokens(after));
    let start = zip(&before, &after).take_while(|(a, b)| a == b).count();
    let (before, after) = (&before[start..], &after[start..]);
    let end = zip(before.iter().rev(), after.iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let (before, rest) = before.split_at(before.len() - end);
    let after = &after[..after.len() - end];
    (!splits_a_contraction(rest)).then(|| (before.to_vec(), after.to_vec()))
}

fn tokens(text: &str) -> Vec<&str> {
    let mut tokens = Vec::new();
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let end = if first.is_alphanumeric() {
            rest.find(|c: char| !c.is_alphanumeric())
                .unwrap_or(rest.len())
        } else {
            first.len_utf8()
        };
        let (token, after) = rest.split_at(end);
        tokens.push(token);
        rest = after;
    }
    tokens
}

fn splits_a_contraction(rest: &[&str]) -> bool {
    matches!(rest, ["'" | "’", ending, ..] if is_word(ending) && *ending != "s")
}

fn is_word(token: &str) -> bool {
    token.starts_with(char::is_alphanumeric)
}

fn is_short(run: &[&str]) -> bool {
    (1..=MAX_WORDS).contains(&run.concat().split_whitespace().count())
}

fn share_a_word(replaced: &[&str], replacement: &[&str]) -> bool {
    replaced
        .iter()
        .any(|token| is_word(token) && replacement.contains(token))
}

#[cfg(test)]
mod tests;
