use std::collections::{BTreeSet, HashMap, HashSet};

use super::notes_request::{
    asks_what_i_wrote, clauses, says_notes_or_my_note, topic_of_notes_request,
};
use super::words::{NOTE_WORD, terms};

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

struct Search {
    words: HashSet<String>,
    every_note_matches: bool,
    lines_about_notes_match: bool,
    keeps_lines_without_neighbors: bool,
}

impl Search {
    fn for_question(question: &str) -> Self {
        let clauses = clauses(question);
        let names_notes = says_notes_or_my_note(question);
        if !names_notes && clauses.iter().any(|clause| asks_what_i_wrote(clause)) {
            return Self::for_what_i_wrote(&clauses);
        }
        Self {
            words: terms(question),
            every_note_matches: names_notes,
            lines_about_notes_match: true,
            keeps_lines_without_neighbors: names_notes && clauses.len() > 1,
        }
    }

    fn for_what_i_wrote(clauses: &[&str]) -> Self {
        let mut words = HashSet::new();
        let mut every_note_matches = false;
        for clause in clauses {
            if asks_what_i_wrote(clause) {
                let topic = topic_of_notes_request(clause);
                every_note_matches |= topic.is_empty();
                words.extend(topic);
            } else {
                words.extend(terms(clause));
            }
        }
        let lines_about_notes_match = words.contains(NOTE_WORD);
        if every_note_matches {
            words.insert(NOTE_WORD.to_owned());
        }
        Self {
            words,
            every_note_matches,
            lines_about_notes_match,
            keeps_lines_without_neighbors: every_note_matches && clauses.len() > 1,
        }
    }

    fn matches_in_passage(&self, text: &str) -> HashSet<String> {
        let mut words = terms(text);
        if self.every_note_matches {
            words.insert(NOTE_WORD.to_owned());
        }
        self.wanted_among(words)
    }

    fn matches_in_segment(&self, text: &str) -> HashSet<String> {
        let mut words = terms(text);
        if !self.lines_about_notes_match {
            words.remove(NOTE_WORD);
        }
        self.wanted_among(words)
    }

    fn wanted_among(&self, mut words: HashSet<String>) -> HashSet<String> {
        words.retain(|word| self.words.contains(word));
        words
    }
}

pub fn select(
    question: &str,
    passages: &[&str],
    segments: &[&str],
    budget: usize,
    cost: &mut dyn FnMut(Doc) -> usize,
) -> Selection {
    let search = Search::for_question(question);
    let ranked = best_matches_first(&matched_words(&search, passages, segments));
    let mut picker = Picker::new(budget, cost);
    for &doc in &ranked {
        let added = picker.add_if_it_fits(&with_neighbors(doc, segments.len()));
        if !added && search.keeps_lines_without_neighbors && is_segment(doc) {
            picker.add_if_it_fits(&[doc]);
        }
    }
    if picker.segments.is_empty() {
        picker.add_first_that_fits(ranked.into_iter().filter(|&doc| is_segment(doc)));
    }
    picker.into_selection()
}

fn matched_words(
    search: &Search,
    passages: &[&str],
    segments: &[&str],
) -> Vec<(Doc, HashSet<String>)> {
    let passages = passages
        .iter()
        .enumerate()
        .map(|(i, text)| (Doc::Passage(i), search.matches_in_passage(text)));
    let segments = segments
        .iter()
        .enumerate()
        .map(|(i, text)| (Doc::Segment(i), search.matches_in_segment(text)));
    passages.chain(segments).collect()
}

fn best_matches_first(docs: &[(Doc, HashSet<String>)]) -> Vec<Doc> {
    let mut frequency: HashMap<&str, usize> = HashMap::new();
    for word in docs.iter().flat_map(|(_, matched)| matched) {
        *frequency.entry(word).or_default() += 1;
    }
    let rarity = |word: &String| (1.0 + docs.len() as f64 / frequency[word.as_str()] as f64).ln();
    let mut scored: Vec<(f64, Doc)> = docs
        .iter()
        .filter(|(_, matched)| !matched.is_empty())
        .map(|(doc, matched)| (matched.iter().map(rarity).sum(), *doc))
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    scored.into_iter().map(|(_, doc)| doc).collect()
}

fn is_segment(doc: Doc) -> bool {
    matches!(doc, Doc::Segment(_))
}

fn with_neighbors(doc: Doc, segment_count: usize) -> Vec<Doc> {
    match doc {
        Doc::Passage(_) => vec![doc],
        Doc::Segment(i) => (i.saturating_sub(1)..=(i + 1).min(segment_count - 1))
            .map(Doc::Segment)
            .collect(),
    }
}

struct Picker<'a> {
    remaining: usize,
    cost: &'a mut dyn FnMut(Doc) -> usize,
    passages: BTreeSet<usize>,
    segments: BTreeSet<usize>,
}

impl<'a> Picker<'a> {
    fn new(budget: usize, cost: &'a mut dyn FnMut(Doc) -> usize) -> Self {
        Self {
            remaining: budget,
            cost,
            passages: BTreeSet::new(),
            segments: BTreeSet::new(),
        }
    }

    fn add_if_it_fits(&mut self, docs: &[Doc]) -> bool {
        let new_docs: Vec<Doc> = docs.iter().copied().filter(|&doc| !self.has(doc)).collect();
        let price: usize = new_docs.iter().map(|&doc| (self.cost)(doc)).sum();
        let Some(left) = self.remaining.checked_sub(price) else {
            return false;
        };
        self.remaining = left;
        for doc in new_docs {
            match doc {
                Doc::Passage(i) => self.passages.insert(i),
                Doc::Segment(i) => self.segments.insert(i),
            };
        }
        true
    }

    fn add_first_that_fits(&mut self, docs: impl Iterator<Item = Doc>) {
        for doc in docs {
            if self.add_if_it_fits(&[doc]) {
                return;
            }
        }
    }

    fn has(&self, doc: Doc) -> bool {
        match doc {
            Doc::Passage(i) => self.passages.contains(&i),
            Doc::Segment(i) => self.segments.contains(&i),
        }
    }

    fn into_selection(self) -> Selection {
        Selection {
            passages: self.passages.into_iter().collect(),
            segments: self.segments.into_iter().collect(),
        }
    }
}

#[cfg(test)]
mod tests;
