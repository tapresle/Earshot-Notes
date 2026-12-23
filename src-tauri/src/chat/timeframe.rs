use std::collections::HashSet;

use super::retrieve::asks_about_notes;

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

#[cfg(test)]
mod tests;
