use std::borrow::Cow;
use std::collections::HashMap;

use serde::{Deserialize, Serialize};

pub const MAX_TERMS: usize = 200;
pub const MAX_HEARD_AS: usize = 20;
pub const MAX_LENGTH: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Term {
    pub term: String,
    #[serde(default)]
    pub heard_as: Vec<String>,
}

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum VocabularyError {
    #[error("the vocabulary can have at most {MAX_TERMS} terms")]
    TooManyTerms,
    #[error("a term can't be empty")]
    EmptyTerm,
    #[error("\"{0}\" is longer than {MAX_LENGTH} characters")]
    TooLong(String),
    #[error("\"{0}\" can't contain line breaks or other control characters")]
    ControlCharacter(String),
    #[error("\"{0}\" is listed more than once")]
    DuplicateTerm(String),
    #[error("the vocabulary already spells \"{term}\" as \"{existing}\"")]
    SpelledDifferently { term: String, existing: String },
    #[error("\"{0}\" can have at most {MAX_HEARD_AS} mishearings")]
    TooManyHeardAs(String),
    #[error("the mishearing \"{0}\" can only contain letters, numbers, and spaces")]
    UnmatchableHeardAs(String),
    #[error("\"{heard}\" is listed under both \"{first}\" and \"{second}\"")]
    HeardTwice {
        heard: String,
        first: String,
        second: String,
    },
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Vocabulary {
    terms: Vec<Term>,
    rules: Vec<(Vec<String>, String)>,
}

impl Vocabulary {
    pub fn new(terms: Vec<Term>) -> Result<Self, VocabularyError> {
        if terms.len() > MAX_TERMS {
            return Err(VocabularyError::TooManyTerms);
        }
        let mut cleaned = Vec::with_capacity(terms.len());
        let mut seen_terms = HashMap::new();
        let mut owners: HashMap<Vec<String>, String> = HashMap::new();
        let mut rules = Vec::new();
        for term in terms {
            let name = checked(&term.term)?;
            if name.is_empty() {
                return Err(VocabularyError::EmptyTerm);
            }
            if seen_terms.insert(name.to_lowercase(), ()).is_some() {
                return Err(VocabularyError::DuplicateTerm(name));
            }
            let mut heard_as = Vec::new();
            for heard in &term.heard_as {
                let heard = checked(heard)?;
                if heard.is_empty() {
                    continue;
                }
                let words = words_of(&heard)
                    .ok_or_else(|| VocabularyError::UnmatchableHeardAs(heard.clone()))?;
                match owners.get(&words) {
                    Some(owner) if *owner == name => continue,
                    Some(owner) => {
                        return Err(VocabularyError::HeardTwice {
                            heard,
                            first: owner.clone(),
                            second: name,
                        });
                    }
                    None => {}
                }
                owners.insert(words.clone(), name.clone());
                rules.push((words, name.clone()));
                heard_as.push(heard);
            }
            if heard_as.len() > MAX_HEARD_AS {
                return Err(VocabularyError::TooManyHeardAs(name));
            }
            cleaned.push(Term {
                term: name,
                heard_as,
            });
        }
        rules.sort_by_key(|(words, _)| std::cmp::Reverse(words.len()));
        Ok(Self {
            terms: cleaned,
            rules,
        })
    }

    pub fn with_mishearing(&self, term: &str, heard_as: &str) -> Result<Self, VocabularyError> {
        let mut terms = self.terms.clone();
        let same_term = terms
            .iter_mut()
            .find(|known| known.term.to_lowercase() == term.to_lowercase());
        match same_term {
            Some(known) if known.term == term => known.heard_as.push(heard_as.to_owned()),
            Some(known) => {
                return Err(VocabularyError::SpelledDifferently {
                    term: term.to_owned(),
                    existing: known.term.clone(),
                });
            }
            None => terms.push(Term {
                term: term.to_owned(),
                heard_as: vec![heard_as.to_owned()],
            }),
        }
        Self::new(terms)
    }

    pub fn terms(&self) -> &[Term] {
        &self.terms
    }

    pub fn is_empty(&self) -> bool {
        self.terms.is_empty()
    }

    pub fn keywords(&self) -> Option<String> {
        (!self.terms.is_empty()).then(|| {
            self.terms
                .iter()
                .map(|t| t.term.as_str())
                .collect::<Vec<_>>()
                .join("\n")
        })
    }

    pub fn apply<'a>(&self, text: &'a str) -> Cow<'a, str> {
        if self.rules.is_empty() {
            return Cow::Borrowed(text);
        }
        let words = word_spans(text);
        let mut out = String::new();
        let mut copied = 0;
        let mut i = 0;
        while i < words.len() {
            match self.rule_at(text, &words, i) {
                Some((len, term)) => {
                    out.push_str(&text[copied..words[i].0]);
                    out.push_str(term);
                    copied = words[i + len - 1].1;
                    i += len;
                }
                None => i += 1,
            }
        }
        if copied == 0 && out.is_empty() {
            return Cow::Borrowed(text);
        }
        out.push_str(&text[copied..]);
        Cow::Owned(out)
    }

    fn rule_at(&self, text: &str, words: &[(usize, usize)], start: usize) -> Option<(usize, &str)> {
        self.rules.iter().find_map(|(rule, term)| {
            let candidate = words.get(start..start + rule.len())?;
            let same_words = candidate.iter().zip(rule).all(|(&(from, to), word)| {
                text[from..to]
                    .chars()
                    .flat_map(char::to_lowercase)
                    .eq(word.chars())
            });
            let spaced = candidate
                .windows(2)
                .all(|pair| text[pair[0].1..pair[1].0].chars().all(char::is_whitespace));
            (same_words && spaced).then_some((rule.len(), term.as_str()))
        })
    }
}

fn checked(entry: &str) -> Result<String, VocabularyError> {
    let entry = entry.trim();
    if entry.chars().any(char::is_control) {
        return Err(VocabularyError::ControlCharacter(entry.to_owned()));
    }
    if entry.chars().count() > MAX_LENGTH {
        return Err(VocabularyError::TooLong(entry.to_owned()));
    }
    Ok(entry.to_owned())
}

fn words_of(heard: &str) -> Option<Vec<String>> {
    if !heard
        .chars()
        .all(|c| c.is_alphanumeric() || c.is_whitespace())
    {
        return None;
    }
    Some(heard.split_whitespace().map(str::to_lowercase).collect())
}

fn word_spans(text: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut start = None;
    for (index, c) in text.char_indices() {
        match (c.is_alphanumeric(), start) {
            (true, None) => start = Some(index),
            (false, Some(from)) => {
                spans.push((from, index));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(from) = start {
        spans.push((from, text.len()));
    }
    spans
}

#[cfg(test)]
mod tests;
