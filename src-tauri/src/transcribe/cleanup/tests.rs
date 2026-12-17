use super::*;

#[test]
fn removes_fillers_and_fixes_capitals() {
    assert_eq!(clean("Um, so, uh, we ship Friday."), "So, we ship Friday.");
    assert_eq!(clean("We um ship Friday."), "We ship Friday.");
    assert_eq!(
        clean("The webhook, uh, retries three times. Um, then it gives up."),
        "The webhook, retries three times. Then it gives up."
    );
}

#[test]
fn keeps_the_sentence_end_of_a_removed_filler() {
    assert_eq!(clean("We ship Friday, uh."), "We ship Friday.");
    assert_eq!(clean("Does that work, um?"), "Does that work?");
    assert_eq!(clean("We ship Friday, uh. Okay?"), "We ship Friday. Okay?");
    assert_eq!(clean("We ship Friday. Um. Okay?"), "We ship Friday. Okay?");
}

#[test]
fn doesnt_end_on_a_comma() {
    assert_eq!(clean("So we ship Friday, um"), "So we ship Friday");
    assert_eq!(clean("So we ship Friday; uh,"), "So we ship Friday");
}

#[test]
fn matches_every_listed_filler_in_any_case() {
    for filler in [
        "um", "Uh", "UHM", "ah", "er", "erm", "hm", "hmm", "mm", "mhm", "Ummm", "uhhh", "hmmmm",
        "mmm",
    ] {
        assert_eq!(
            clean(&format!("{filler}, ship it.")),
            "Ship it.",
            "{filler}"
        );
    }
}

#[test]
fn keeps_words_that_contain_a_filler() {
    for text in [
        "The umbrella is in the humming server room.",
        "Uhura reviewed the erratum.",
        "Ahead of the err message, mmap it.",
        "Uh-huh, that works.",
        "Sign it, M. Ortiz.",
    ] {
        assert_eq!(clean(text), text);
    }
}

#[test]
fn keeps_words_with_meaning() {
    let text = "So, like, you know, we ship Friday.";

    assert_eq!(clean(text), text);
}

#[test]
fn returns_nothing_when_only_fillers_are_left() {
    assert_eq!(clean("Um. Uh."), "");
    assert_eq!(clean("Um, ah, hmm."), "");
    assert_eq!(clean("..."), "");
    assert_eq!(clean(""), "");
}

#[test]
fn tidies_spacing() {
    assert_eq!(clean("  We  ship,   um,  Friday. "), "We ship, Friday.");
}
