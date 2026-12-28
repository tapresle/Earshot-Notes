use std::collections::{HashMap, HashSet};

use super::notes_request::{
    FILLER_WORDS, NOTES_REQUEST_WORDS, asks_what_i_wrote, clauses, says_notes_or_my_note,
};
use super::timeframe::without_period_phrases;
use super::words::{stem, terms};

pub fn question_for_search<'a>(question: &'a str, previous: Option<&'a str>) -> &'a str {
    let refers_back = |word: &str| {
        [
            "he", "she", "it", "they", "them", "this", "that", "these", "those",
        ]
        .iter()
        .any(|reference| word.eq_ignore_ascii_case(reference))
    };
    let words: Vec<&str> = question
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    let refers_back_any = words
        .iter()
        .enumerate()
        .any(|(i, word)| (i == 0 && word.eq_ignore_ascii_case("and")) || refers_back(word));
    let wanted = terms(question);
    previous
        .filter(|_| {
            refers_back_any
                && ((!wanted.is_empty()
                    && wanted
                        .iter()
                        .all(|word| matches!(word.as_str(), "ask" | "explain")))
                    || (wanted.is_empty()
                        && words
                            .first()
                            .is_some_and(|word| word.eq_ignore_ascii_case("and"))))
        })
        .unwrap_or(question)
}

#[derive(Debug, Default, PartialEq)]
pub struct Selection {
    pub passages: Vec<usize>,
    pub segments: Vec<usize>,
}

impl Selection {
    pub fn is_empty(&self) -> bool {
        self.passages.is_empty() && self.segments.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Doc {
    Passage(usize),
    Segment(usize),
}

pub fn select(
    question: &str,
    passages: &[&str],
    segments: &[&str],
    budget: usize,
    cost: &mut dyn FnMut(Doc) -> usize,
) -> Selection {
    let notes_word = stem("notes");
    let mut wanted = terms(question);
    let names_notes = says_notes_or_my_note(question);
    let implicit_notes = !names_notes
        && clauses(question)
            .iter()
            .any(|clause| asks_what_i_wrote(clause));
    let mut asks_for_every_note = names_notes;
    let mut note_lines_match = true;
    if implicit_notes {
        let notes_request = terms(&[NOTES_REQUEST_WORDS, FILLER_WORDS].join(" "));
        wanted = clauses(question)
            .into_iter()
            .flat_map(|clause| {
                if !asks_what_i_wrote(clause) {
                    return terms(clause);
                }
                let mut words = terms(&without_period_phrases(clause));
                words.retain(|word| !notes_request.contains(word));
                asks_for_every_note |= words.is_empty();
                words
            })
            .collect();
        note_lines_match = wanted.contains(&notes_word);
        if asks_for_every_note {
            wanted.insert(notes_word.clone());
        }
    }
    let docs: Vec<(Doc, HashSet<String>)> = passages
        .iter()
        .enumerate()
        .map(|(i, text)| {
            let mut words = terms(text);
            if asks_for_every_note {
                words.insert(notes_word.clone());
            }
            (Doc::Passage(i), words)
        })
        .chain(segments.iter().enumerate().map(|(i, text)| {
            let mut words = terms(text);
            if !note_lines_match {
                words.remove(&notes_word);
            }
            (Doc::Segment(i), words)
        }))
        .collect();
    let mut frequency: HashMap<&str, usize> = HashMap::new();
    for (_, words) in &docs {
        for word in words.iter().filter(|w| wanted.contains(*w)) {
            *frequency.entry(word).or_default() += 1;
        }
    }
    let weight = |word: &str| (1.0 + docs.len() as f64 / frequency[word] as f64).ln();
    let mut scored: Vec<(f64, usize)> = docs
        .iter()
        .enumerate()
        .filter_map(|(i, (_, words))| {
            let score: f64 = words
                .iter()
                .filter(|w| wanted.contains(*w))
                .map(|w| weight(w))
                .sum();
            (score > 0.0).then_some((score, i))
        })
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));

    let mixed_notes_question = asks_for_every_note && clauses(question).len() > 1;
    let mut chosen_passages = HashSet::new();
    let mut chosen_segments = HashSet::new();
    let mut spent = 0;
    for &(_, i) in &scored {
        let mut wanted_docs: Vec<Doc> = match docs[i].0 {
            Doc::Passage(p) if !chosen_passages.contains(&p) => vec![Doc::Passage(p)],
            Doc::Segment(s) => (s.saturating_sub(1)..=(s + 1).min(segments.len() - 1))
                .filter(|n| !chosen_segments.contains(n))
                .map(Doc::Segment)
                .collect(),
            Doc::Passage(_) => continue,
        };
        let mut price: usize = wanted_docs.iter().map(|d| cost(*d)).sum();
        let remaining = budget - spent;
        if price > remaining {
            let Doc::Segment(segment) = docs[i].0 else {
                continue;
            };
            if !mixed_notes_question || chosen_segments.contains(&segment) {
                continue;
            }
            price = cost(Doc::Segment(segment));
            if price > remaining {
                continue;
            }
            wanted_docs.clear();
            wanted_docs.push(Doc::Segment(segment));
        }
        spent += price;
        for doc in wanted_docs {
            match doc {
                Doc::Passage(p) => chosen_passages.insert(p),
                Doc::Segment(s) => chosen_segments.insert(s),
            };
        }
    }
    if chosen_segments.is_empty() {
        for (_, i) in scored {
            let Doc::Segment(segment) = docs[i].0 else {
                continue;
            };
            if cost(Doc::Segment(segment)) <= budget - spent {
                chosen_segments.insert(segment);
                break;
            }
        }
    }
    let mut selection = Selection {
        passages: chosen_passages.into_iter().collect(),
        segments: chosen_segments.into_iter().collect(),
    };
    selection.passages.sort_unstable();
    selection.segments.sort_unstable();
    selection
}

#[cfg(test)]
mod tests;
