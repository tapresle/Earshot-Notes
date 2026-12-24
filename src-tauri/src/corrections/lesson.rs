use std::iter::zip;

use crate::vocabulary::{Term, Vocabulary};

const MAX_WORDS: usize = 4;
const MAX_NAME_WORDS: usize = 2;

#[derive(Debug, PartialEq)]
pub struct Lesson {
    pub term: String,
    pub heard_as: String,
}

pub fn lesson(previous: &str, heard: &str, edited: &str) -> Option<Lesson> {
    let previous = single_spaced(previous);
    let (before, after) = (tokens(&previous), tokens(edited));
    let change = Change::between(&before, &after);
    if !change.is_short()
        || change.shares_a_word()
        || change.splits_a_word()
        || change.rewrites_the_line()
        || change.replaces_a_number()
    {
        return None;
    }
    let lesson = Lesson {
        term: change.replacement.concat().trim().to_owned(),
        heard_as: change.replaced.concat().trim().to_owned(),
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

struct Change<'a> {
    start: &'a [&'a str],
    replaced: &'a [&'a str],
    replacement: &'a [&'a str],
    rest: &'a [&'a str],
}

impl<'a> Change<'a> {
    fn between(before: &'a [&'a str], after: &'a [&'a str]) -> Self {
        let same_start = zip(before, after).take_while(|(a, b)| a == b).count();
        let (start, before) = before.split_at(same_start);
        let after = &after[same_start..];
        let same_end = zip(before.iter().rev(), after.iter().rev())
            .take_while(|(a, b)| a == b)
            .count();
        let (replaced, rest) = before.split_at(before.len() - same_end);
        Self {
            start,
            replaced,
            replacement: &after[..after.len() - same_end],
            rest,
        }
    }

    fn is_short(&self) -> bool {
        [self.replaced, self.replacement]
            .into_iter()
            .all(|run| (1..=MAX_WORDS).contains(&word_count(run)))
    }

    fn shares_a_word(&self) -> bool {
        self.replaced
            .iter()
            .any(|token| is_word(token) && self.replacement.contains(token))
    }

    fn splits_a_word(&self) -> bool {
        let joined_before =
            matches!(self.start, [.., word, joint] if is_word(word) && is_joint(joint));
        let joined_after =
            matches!(self.rest, [joint, word, ..] if is_joint(joint) && is_word(word));
        let possessive = matches!(self.rest, ["'" | "’", "s", ..]);
        joined_before || (joined_after && !possessive)
    }

    fn replaces_a_number(&self) -> bool {
        !self.replaced.concat().contains(char::is_alphabetic)
    }

    fn rewrites_the_line(&self) -> bool {
        let whole_line = !self.start.iter().chain(self.rest).any(|t| is_word(t));
        whole_line
            && word_count(self.replaced) > MAX_NAME_WORDS
            && word_count(self.replacement) > MAX_NAME_WORDS
    }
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

fn is_word(token: &str) -> bool {
    token.starts_with(char::is_alphanumeric)
}

fn is_joint(token: &str) -> bool {
    !is_word(token) && !token.starts_with(char::is_whitespace)
}

fn word_count(run: &[&str]) -> usize {
    run.concat().split_whitespace().count()
}

#[cfg(test)]
mod tests;
