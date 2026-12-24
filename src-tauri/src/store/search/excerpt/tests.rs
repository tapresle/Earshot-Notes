use super::*;

fn shown(text: &str, words: &[&str]) -> String {
    let mut matched: Vec<Range<usize>> = words
        .iter()
        .flat_map(|word| {
            text.match_indices(word)
                .map(|(at, found)| at..at + found.len())
        })
        .collect();
    matched.sort_by_key(|range| range.start);
    excerpt(text, &matched)
        .into_iter()
        .map(|piece| match piece.matched {
            true => format!("[{}]", piece.text),
            false => piece.text,
        })
        .collect()
}

#[test]
fn keeps_a_short_text_whole_and_marks_every_match() {
    assert_eq!(
        shown("The budget is final, budget done.", &["budget"]),
        "The [budget] is final, [budget] done."
    );
    assert_eq!(shown("budget", &["budget"]), "[budget]");
}

#[test]
fn cuts_a_long_text_at_words_around_the_first_match() {
    let text = format!(
        "{}the budget is final {}",
        "before ".repeat(20),
        "after ".repeat(40)
    );

    let shown = shown(&text, &["budget"]);

    assert!(
        shown.starts_with("…before before before the [budget] is final after "),
        "{shown}"
    );
    assert!(shown.ends_with("after…"), "{shown}");
    assert!(shown.chars().count() <= LENGTH + "[]……".chars().count());
}

#[test]
fn cuts_text_without_spaces_between_characters() {
    let text = format!("{}é議{}", "漢".repeat(80), "字".repeat(200));

    let shown = shown(&text, &["議"]);

    assert!(shown.starts_with("…漢"), "{shown}");
    assert!(shown.contains("é[議]字"), "{shown}");
    assert!(shown.ends_with("字…"), "{shown}");
}

#[test]
fn keeps_a_match_that_is_longer_than_the_excerpt() {
    let word = "a".repeat(LENGTH * 2);

    assert_eq!(
        shown(&format!("{word} tail"), &[word.as_str()]),
        format!("[{word}]…")
    );
}

#[test]
fn leaves_markup_in_the_text_as_plain_characters() {
    assert_eq!(
        shown("<b>budget</b> & more", &["budget"]),
        "<b>[budget]</b> & more"
    );
}

#[test]
fn shows_nothing_without_a_match() {
    assert!(excerpt("The budget is final.", &[]).is_empty());
}
