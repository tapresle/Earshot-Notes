use std::collections::{HashMap, HashSet};

const STOP_WORDS: &[&str] = &[
    "a", "about", "after", "all", "also", "am", "an", "and", "any", "are", "as", "at", "be",
    "been", "before", "but", "by", "can", "could", "did", "do", "does", "for", "from", "get",
    "got", "had", "has", "have", "he", "her", "him", "his", "how", "i", "if", "in", "into", "is",
    "it", "its", "just", "let", "me", "meet", "meeting", "my", "of", "on", "or", "our", "out",
    "said", "say", "says", "she", "should", "so", "some", "than", "that", "the", "their", "them",
    "then", "there", "these", "they", "this", "those", "to", "up", "us", "was", "we", "were",
    "what", "when", "where", "which", "who", "whom", "why", "will", "with", "would", "you", "your",
];

pub fn terms(text: &str) -> HashSet<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() > 1)
        .map(str::to_lowercase)
        .filter(|w| !STOP_WORDS.contains(&w.as_str()))
        .map(|w| stem(&w))
        .collect()
}

fn stem(word: &str) -> String {
    let n = word.chars().count();
    for (suffix, min, replacement) in [
        ("ies", 5, "y"),
        ("ing", 6, ""),
        ("ed", 5, ""),
        ("es", 5, ""),
        ("s", 4, ""),
        ("e", 5, ""),
    ] {
        if n >= min && word.ends_with(suffix) && !(suffix == "s" && word.ends_with("ss")) {
            return format!("{}{replacement}", &word[..word.len() - suffix.len()]);
        }
    }
    word.to_owned()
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
    let wanted = terms(question);
    let docs: Vec<(Doc, HashSet<String>)> = passages
        .iter()
        .enumerate()
        .map(|(i, text)| {
            let mut words = terms(text);
            words.insert(stem("notes"));
            (Doc::Passage(i), words)
        })
        .chain(
            segments
                .iter()
                .enumerate()
                .map(|(i, text)| (Doc::Segment(i), terms(text))),
        )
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

    let mut chosen_passages = HashSet::new();
    let mut chosen_segments = HashSet::new();
    let mut spent = 0;
    for (_, i) in scored {
        let wanted_docs: Vec<Doc> = match docs[i].0 {
            Doc::Passage(p) if !chosen_passages.contains(&p) => vec![Doc::Passage(p)],
            Doc::Segment(s) => (s.saturating_sub(1)..=(s + 1).min(segments.len() - 1))
                .filter(|n| !chosen_segments.contains(n))
                .map(Doc::Segment)
                .collect(),
            Doc::Passage(_) => continue,
        };
        let price: usize = wanted_docs.iter().map(|d| cost(*d)).sum();
        if spent + price > budget {
            continue;
        }
        spent += price;
        for doc in wanted_docs {
            match doc {
                Doc::Passage(p) => chosen_passages.insert(p),
                Doc::Segment(s) => chosen_segments.insert(s),
            };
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
