use super::*;

fn learned(heard: &str, edited: &str) -> Option<(String, String)> {
    lesson(heard, heard, edited).map(|l| (l.heard_as, l.term))
}

fn pair(heard_as: &str, term: &str) -> Option<(String, String)> {
    Some((heard_as.into(), term.into()))
}

#[test]
fn learns_one_short_run_of_words() {
    for (heard, edited, expected) in [
        (
            "Ask cora vina today.",
            "Ask Corvina today.",
            pair("cora vina", "Corvina"),
        ),
        ("Send it to data.", "Send it to Dana.", pair("data", "Dana")),
        (
            "Cora vina's plan",
            "Corvina's plan",
            pair("Cora vina", "Corvina"),
        ),
        (
            "Run node jess.",
            "Run Node.js.",
            pair("node jess", "Node.js"),
        ),
        (
            "We use see plus plus.",
            "We use C++.",
            pair("see plus plus", "C++"),
        ),
        (
            "Parse the jason file",
            "Parse the JSON file",
            pair("jason", "JSON"),
        ),
        (
            "Parse the json file",
            "Parse the JSON file",
            pair("json", "JSON"),
        ),
        (
            "Open blue fin ledger",
            "Open Bluefin Ledger",
            pair("blue fin ledger", "Bluefin Ledger"),
        ),
        (
            "Our a b c d plan",
            "Our Abecedary plan",
            pair("a b c d", "Abecedary"),
        ),
        (
            "Ask zoë vina now",
            "Ask Zoévina now",
            pair("zoë vina", "Zoévina"),
        ),
    ] {
        assert_eq!(learned(heard, edited), expected, "{heard} -> {edited}");
    }
}

#[test]
fn learns_nothing_from_a_rewrite() {
    for (heard, edited) in [
        ("Our a b c d e plan", "Our Abecedary plan"),
        ("Ask Abecedary now", "Ask a b c d e now"),
        (
            "We ship it on Friday if we can",
            "Maybe the team releases next week",
        ),
    ] {
        assert_eq!(learned(heard, edited), None, "{heard} -> {edited}");
    }
}

#[test]
fn learns_nothing_from_two_separate_changes() {
    assert_eq!(learned("cora vina met data", "Corvina met Dana"), None);
}

#[test]
fn learns_nothing_when_words_are_only_added_or_removed() {
    assert_eq!(learned("Ask Corvina", "Ask Corvina today"), None);
    assert_eq!(learned("Ask the the team", "Ask the team"), None);
    assert_eq!(learned("Ship it", "Ship it"), None);
}

#[test]
fn learns_nothing_from_punctuation() {
    assert_eq!(learned("Ship it", "Ship it!"), None);
    assert_eq!(learned("Well, yes", "Well. yes"), None);
    assert_eq!(learned("It's don't", "It's won't"), None);
}

#[test]
fn learns_nothing_when_the_rule_would_change_more_of_the_line() {
    assert_eq!(learned("data sent data", "Dana sent data"), None);
}

#[test]
fn learns_nothing_when_transcription_did_not_hear_the_replaced_words() {
    assert_eq!(
        lesson("Ask Dana now", "Ask data now", "Ask Donna now"),
        None
    );
}

#[test]
fn learns_from_a_second_edit_of_the_same_line() {
    assert_eq!(
        lesson("Corvina met data", "cora vina met data", "Corvina met Dana"),
        Some(Lesson {
            term: "Dana".into(),
            heard_as: "data".into(),
        })
    );
}

#[test]
fn learns_nothing_from_a_part_of_a_word_or_a_number() {
    for (heard, edited) in [
        ("I'll send it", "I'd send it"),
        ("I’ll send it", "I’ve send it"),
        ("We don't know", "We won't know"),
        ("Use 3.5 now", "Use 3.6 now"),
        ("Use 3.5 now", "Use 4.5 now"),
        ("At 10:30 sharp", "At 10:45 sharp"),
        ("Pay $1,500 now", "Pay $1,600 now"),
        ("Send the e-mail", "Send the f-mail"),
    ] {
        assert_eq!(learned(heard, edited), None, "{heard} -> {edited}");
    }
}

#[test]
fn learns_nothing_when_the_whole_line_changes() {
    for (heard, edited) in [
        ("Sounds good.", "That works."),
        ("Yes.", "We can do that."),
        ("Okay.", "No, not yet."),
        ("I think so.", "Maybe."),
        ("See you tomorrow then.", "Goodbye."),
        ("Sounds good to me", "That works for us"),
        ("Cora vina.", "Corvina."),
        ("It's.", "That's."),
        ("It’s.", "That’s."),
    ] {
        assert_eq!(learned(heard, edited), None, "{heard} -> {edited}");
    }
}

#[test]
fn learns_when_one_other_word_of_the_line_stays() {
    for (heard, edited) in [
        ("Ask cora vina.", "Ask Corvina."),
        ("Cora vina called.", "Corvina called."),
        ("Cora vina's plan", "Corvina's plan"),
    ] {
        assert!(learned(heard, edited).is_some(), "{heard} -> {edited}");
    }
}

#[test]
fn learns_nothing_from_a_number() {
    assert_eq!(learned("Meet at 5 today", "Meet at 6 today"), None);
    assert_eq!(learned("We need 10 20", "We need 1020"), None);
    assert_eq!(
        learned("Use gpt4 now", "Use GPT-4 now"),
        pair("gpt4", "GPT-4")
    );
}
