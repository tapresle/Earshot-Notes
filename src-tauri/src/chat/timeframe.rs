use std::collections::HashSet;
use std::ops::Range;

use super::retrieve::{FILLER_WORDS, asks_about_notes, lowercase_words, terms};

const DISCUSSION_WORDS: &str = "decide decided decision agree agreed discuss discussion talk \
    happen cover mention topics come came call around go going conclude speak spoke raise bring \
    brought";
const CHANGE_WORDS: &str = "change changed";
const COMPARISON_WORDS: &[&str] = &[
    "later",
    "after",
    "afterward",
    "afterwards",
    "earlier",
    "beforehand",
    "since",
    "still",
    "now",
    "compare",
    "compared",
    "differ",
    "different",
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
    if asks_about_notes(question) {
        return None;
    }
    let words = lowercase_words(question);
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    phrase_timeframe(&words).filter(|timeframe| {
        let phrases = PeriodPhrases::find(&words, *timeframe);
        let other_words = phrases.words_outside(&words);
        !compares_times(&other_words)
            && (phrases.name_the_meeting(&words) || has_no_topic(&other_words))
    })
}

struct PeriodPhrases {
    spans: Vec<Range<usize>>,
}

impl PeriodPhrases {
    fn find(words: &[&str], timeframe: MeetingTimeframe) -> Self {
        let spans = MeetingTimeframe::PHRASES
            .iter()
            .filter(|(period, _)| *period == timeframe)
            .flat_map(|(_, phrase)| {
                (0..words.len())
                    .filter(|&start| words[start..].starts_with(phrase))
                    .map(|start| start..start + phrase.len())
            })
            .collect();
        Self { spans }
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
            words[span.clone()]
                .iter()
                .any(|word| matches!(*word, "meeting" | "call"))
                || matches!(
                    &words[span.end..],
                    ["of" | "in", "the" | "this" | "our", "meeting" | "call", ..]
                        | ["the" | "this" | "our", "meeting" | "call", ..]
                )
        })
    }
}

fn compares_times(words: &[&str]) -> bool {
    let found = terms(&words.join(" "));
    let mentions = |list: &str| !found.is_disjoint(&terms(list));
    words.iter().any(|word| COMPARISON_WORDS.contains(word))
        || (mentions(CHANGE_WORDS) && mentions(DISCUSSION_WORDS))
}

fn has_no_topic(words: &[&str]) -> bool {
    let general = terms(&[DISCUSSION_WORDS, CHANGE_WORDS, FILLER_WORDS].join(" "));
    terms(&words.join(" ")).is_subset(&general)
}

fn phrase_timeframe(words: &[&str]) -> Option<MeetingTimeframe> {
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
    if compares_periods {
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
            let only_opens_the_question = i == 0 && phrase == ["finally"];
            let tail = &words[i + phrase.len()..];
            if only_opens_the_question
                || (i > 0 && matches!(words[i - 1], "not" | "never"))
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

#[cfg(test)]
mod tests;
