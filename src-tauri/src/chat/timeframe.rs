use std::collections::HashSet;
use std::ops::Range;

use super::notes_request::{FILLER_WORDS, asks_about_notes};
use super::words::{lowercase_words, terms};

const GENERAL_WORDS: &str = "decide decided decision agree agreed discuss discussion talk happen \
    cover mention topics come came call around go going conclude speak spoke raise bring brought \
    change changed make made tell remind show summarize team people main point first last right \
    being actually ok";
const COMPARING_WORDS: &[&str] = &[
    "later",
    "since",
    "afterward",
    "afterwards",
    "beforehand",
    "compare",
    "compared",
    "differ",
];
const REQUEST_WORDS: &[&str] = &[
    "ok",
    "please",
    "can",
    "could",
    "do",
    "you",
    "me",
    "us",
    "tell",
    "remind",
    "show",
    "summarize",
    "explain",
    "remember",
    "know",
    "give",
    "list",
    "recap",
    "summary",
    "a",
    "the",
    "of",
    "i",
    "want",
    "like",
    "to",
];
const QUESTION_WORDS: &[&str] = &[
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
];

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
    let words = lowercase_words(question);
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    mentioned_timeframe(question).filter(|_| {
        let phrases = PeriodPhrases::find(&words);
        let other_words = phrases.words_outside(&words);
        !names_a_second_time(&other_words)
            && !refers_back_to_a_statement(phrases.words_before(&words))
            && (phrases.name_the_meeting(&words) || has_no_topic(&other_words))
    })
}

pub fn mentioned_timeframe(question: &str) -> Option<MeetingTimeframe> {
    if asks_about_notes(question) {
        return None;
    }
    let words = lowercase_words(question);
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    if names_a_range(&words) {
        return None;
    }
    let mut present = HashSet::new();
    let mut about_the_meeting = HashSet::new();
    for &(timeframe, phrase) in MeetingTimeframe::PHRASES {
        for start in starts_of(phrase, &words) {
            present.insert(timeframe);
            if is_about_the_meeting(phrase, start, &words) {
                about_the_meeting.insert(timeframe);
            }
        }
    }
    if present.len() > 1 {
        return None;
    }
    about_the_meeting.into_iter().next()
}

pub fn search_text(question: &str) -> String {
    if mentioned_timeframe(question).is_none() {
        return question.to_owned();
    }
    let question = without_period_phrases(question);
    let general = general_terms();
    let topic: Vec<&str> = question
        .split(' ')
        .filter(|word| terms(word).is_disjoint(&general))
        .collect();
    let topic = topic.join(" ");
    if terms(&topic).is_empty() {
        question
    } else {
        topic
    }
}

pub fn without_period_phrases(text: &str) -> String {
    let words = lowercase_words(text);
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    PeriodPhrases::find(&words).words_outside(&words).join(" ")
}

struct PeriodPhrases {
    spans: Vec<Range<usize>>,
}

impl PeriodPhrases {
    fn find(words: &[&str]) -> Self {
        let spans = MeetingTimeframe::PHRASES
            .iter()
            .flat_map(|(_, phrase)| {
                starts_of(phrase, words).map(|start| start..start + phrase.len())
            })
            .collect();
        Self { spans }
    }

    fn words_before<'a>(&self, words: &'a [&'a str]) -> &'a [&'a str] {
        let last_start = self.spans.iter().map(|span| span.start).max();
        &words[..last_start.unwrap_or(0)]
    }

    fn words_outside<'a>(&self, words: &[&'a str]) -> Vec<&'a str> {
        words
            .iter()
            .enumerate()
            .filter(|(i, _)| !self.spans.iter().any(|span| span.contains(i)))
            .map(|(_, word)| *word)
            .collect()
    }

    fn name_the_meeting(&self, words: &[&str]) -> bool {
        self.spans.iter().any(|span| {
            names_the_meeting(&words[span.clone()])
                || matches!(
                    &words[span.end..],
                    ["of" | "in", "the" | "this" | "our", "meeting" | "call", ..]
                        | ["the" | "this" | "our", "meeting" | "call", ..]
                )
        })
    }
}

fn starts_of<'a>(phrase: &'a [&str], words: &'a [&str]) -> impl Iterator<Item = usize> + 'a {
    (0..words.len()).filter(|&start| words[start..].starts_with(phrase))
}

fn names_the_meeting(words: &[&str]) -> bool {
    words
        .windows(2)
        .any(|pair| matches!(pair, ["the" | "this" | "our", "meeting" | "call"]))
}

fn is_about_the_meeting(phrase: &[&str], start: usize, words: &[&str]) -> bool {
    let tail = &words[start + phrase.len()..];
    let is_denied =
        (start > 0 && matches!(words[start - 1], "not" | "never")) || tail.first() == Some(&"but");
    let only_opens_the_question = start == 0 && phrase == ["finally"];
    if is_denied || only_opens_the_question {
        return false;
    }
    match phrase {
        ["initially"] | ["finally"] | ["early", "on"] | ["late", "on"] => names_the_meeting(words),
        [_, "through"] => starts_a_question(tail) || starts_with_the_meeting(tail),
        _ => match tail {
            ["of", rest @ ..] => starts_with_the_meeting(rest),
            _ => true,
        },
    }
}

fn starts_with_the_meeting(words: &[&str]) -> bool {
    matches!(words, ["the" | "this" | "our", "meeting" | "call", rest @ ..] if starts_a_question(rest))
}

fn starts_a_question(words: &[&str]) -> bool {
    words
        .first()
        .is_none_or(|word| QUESTION_WORDS.contains(word))
}

fn names_a_range(words: &[&str]) -> bool {
    words.windows(3).any(|phrase| match phrase {
        [
            opener @ ("between" | "from"),
            "the",
            "start" | "beginning" | "middle" | "midpoint" | "end",
        ] => words.contains(if *opener == "between" { &"and" } else { &"to" }),
        _ => false,
    })
}

fn names_a_second_time(words: &[&str]) -> bool {
    let asks_what_came_after = words
        .split(|word| *word == "and")
        .skip(1)
        .any(|clause| clause.contains(&"after") || clause.contains(&"earlier"));
    asks_what_came_after || words.iter().any(|word| COMPARING_WORDS.contains(word))
}

fn refers_back_to_a_statement(words: &[&str]) -> bool {
    let asks_for_the_statement =
        matches!(words, ["what" | "which", "was" | "were" | "is" | "are", ..]);
    (1..words.len())
        .filter(|&i| matches!(words[i], "we" | "i" | "they" | "you"))
        .any(|subject| {
            let before = &words[..subject];
            match before {
                [request @ .., "what"] => !request.iter().all(|word| REQUEST_WORDS.contains(word)),
                _ => !asks_for_the_statement && ends_with_a_noun_phrase(before),
            }
        })
}

fn ends_with_a_noun_phrase(words: &[&str]) -> bool {
    let is_noun = |word: &&str| {
        !QUESTION_WORDS.contains(word)
            && !matches!(*word, "meeting" | "call" | "have" | "had" | "and")
    };
    match words {
        [.., "the", noun] => is_noun(noun),
        [.., "the", adjective, noun] => is_noun(adjective) && is_noun(noun),
        _ => false,
    }
}

fn has_no_topic(words: &[&str]) -> bool {
    !words.contains(&"not") && terms(&words.join(" ")).is_subset(&general_terms())
}

fn general_terms() -> HashSet<String> {
    &terms(GENERAL_WORDS) | &terms(FILLER_WORDS)
}

#[cfg(test)]
mod tests;
