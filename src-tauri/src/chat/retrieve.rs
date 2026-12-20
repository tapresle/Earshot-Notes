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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MeetingTimeframe {
    Opening,
    Middle,
    Closing,
}

impl MeetingTimeframe {
    const PHRASES: &[(Self, &[&str])] = &[
        (Self::Opening, &["at", "the", "start"]),
        (Self::Opening, &["near", "the", "start"]),
        (Self::Opening, &["at", "the", "beginning"]),
        (Self::Opening, &["in", "the", "opening", "minutes"]),
        (Self::Opening, &["early", "in", "the", "meeting"]),
        (Self::Opening, &["early", "in", "the", "call"]),
        (Self::Opening, &["initially"]),
        (Self::Opening, &["early", "on"]),
        (Self::Opening, &["in", "the", "first", "part"]),
        (Self::Middle, &["in", "the", "middle"]),
        (Self::Middle, &["around", "the", "middle"]),
        (Self::Middle, &["at", "the", "midpoint"]),
        (Self::Middle, &["halfway", "through"]),
        (Self::Middle, &["midway", "through"]),
        (Self::Closing, &["at", "the", "end"]),
        (Self::Closing, &["near", "the", "end"]),
        (Self::Closing, &["toward", "the", "end"]),
        (Self::Closing, &["towards", "the", "end"]),
        (Self::Closing, &["late", "in", "the", "meeting"]),
        (Self::Closing, &["later", "in", "the", "meeting"]),
        (Self::Closing, &["late", "in", "the", "call"]),
        (Self::Closing, &["finally"]),
        (Self::Closing, &["late", "on"]),
        (Self::Closing, &["in", "the", "last", "part"]),
        (Self::Closing, &["in", "the", "last", "few", "minutes"]),
        (Self::Closing, &["in", "the", "closing", "minutes"]),
    ];
}

pub fn meeting_timeframe(question: &str) -> Option<MeetingTimeframe> {
    let question = question.to_lowercase();
    let words: Vec<_> = question
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    let compares_periods = words.windows(3).any(|phrase| match phrase {
        [
            "between",
            "the",
            "start" | "beginning" | "middle" | "midpoint" | "end",
        ] => words.contains(&"and"),
        [
            "from",
            "the",
            "start" | "beginning" | "middle" | "midpoint" | "end",
        ] => words.contains(&"to"),
        _ => false,
    });
    if compares_periods
        || words.split(|word| *word == "and").skip(1).any(|clause| {
            clause.iter().any(|word| {
                matches!(
                    *word,
                    "later" | "after" | "afterward" | "afterwards" | "earlier" | "beforehand"
                )
            })
        })
    {
        return None;
    }

    let followed_by_question = |words: &[&str]| {
        words.first().is_none_or(|word| {
            [
                "what",
                "which",
                "who",
                "when",
                "where",
                "how",
                "why",
                "did",
                "was",
                "were",
                "is",
                "are",
                "do",
                "does",
                "can",
                "could",
                "would",
                "will",
                "should",
                "about",
                "regarding",
            ]
            .contains(word)
        })
    };
    let mut seen: HashSet<MeetingTimeframe> = HashSet::new();
    let mut found = None;
    for &(timeframe, phrase) in MeetingTimeframe::PHRASES {
        let mut occurs = false;
        let matches_meeting = words.windows(phrase.len()).enumerate().any(|(i, window)| {
            if window != phrase {
                return false;
            }
            occurs = true;
            let tail = &words[i + phrase.len()..];
            if (i > 0 && matches!(words[i - 1], "not" | "never"))
                || tail.first() == Some(&"but")
            {
                return false;
            }
            if phrase.len() == 2 && phrase[1] == "through" {
                return followed_by_question(tail)
                    || matches!(tail, ["the" | "this" | "our", "meeting" | "call", rest @ ..] if followed_by_question(rest));
            }
            !tail.starts_with(&["of"])
                || matches!(tail, ["of", "the" | "this" | "our", "meeting" | "call", rest @ ..] if followed_by_question(rest))
        });
        let bare = matches!(
            phrase,
            ["initially"] | ["finally"] | ["early", "on"] | ["late", "on"]
        );
        let matches_meeting =
            matches_meeting && (!bare || words.contains(&"meeting") || words.contains(&"call"));
        if occurs {
            seen.insert(timeframe);
        }
        if matches_meeting {
            if found.is_some_and(|other| other != timeframe) {
                return None;
            }
            found = Some(timeframe);
        }
    }
    if seen.len() > 1 {
        return None;
    }
    found
}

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

fn asks_what_i_wrote(question: &str) -> bool {
    let question = question.to_lowercase();
    let words: Vec<&str> = question
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    words.windows(3).any(|words| {
        matches!(
            words,
            ["did", "i", "list" | "write" | "jot" | "note" | "record"]
        ) || matches!(words, ["on" | "in", "my", "list"])
    })
}

fn find_and(text: &str, from: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    (from..bytes.len().saturating_sub(4)).find(|&pos| {
        bytes[pos] == b' '
            && bytes[pos + 4] == b' '
            && bytes[pos + 1..pos + 4].eq_ignore_ascii_case(b"and")
    })
}

fn clauses(question: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    for comma_part in question.split(',') {
        let mut start = 0;
        while let Some(pos) = find_and(comma_part, start) {
            parts.push(&comma_part[start..pos]);
            start = pos + 5;
        }
        parts.push(&comma_part[start..]);
    }
    parts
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
    let notes_word = stem("notes");
    let mut wanted = terms(question);
    let implicit_notes = !wanted.contains(&notes_word)
        && clauses(question)
            .iter()
            .any(|clause| asks_what_i_wrote(clause));
    if implicit_notes {
        let notes_request = terms("topics subjects items points list write jot down note record");
        let mut bare_asks_clause = false;
        wanted = clauses(question)
            .into_iter()
            .flat_map(|clause| {
                let mut words = terms(clause);
                if asks_what_i_wrote(clause) {
                    words.retain(|word| !notes_request.contains(word));
                    bare_asks_clause |= words.is_empty();
                }
                words
            })
            .collect();
        if bare_asks_clause {
            wanted.insert(notes_word.clone());
        }
    }
    let docs: Vec<(Doc, HashSet<String>)> = passages
        .iter()
        .enumerate()
        .map(|(i, text)| {
            let mut words = terms(text);
            words.insert(notes_word.clone());
            (Doc::Passage(i), words)
        })
        .chain(segments.iter().enumerate().map(|(i, text)| {
            let mut words = terms(text);
            if implicit_notes {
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

    let mixed_notes_question = wanted.contains(&notes_word) && clauses(question).len() > 1;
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
