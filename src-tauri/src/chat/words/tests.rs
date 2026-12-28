use super::*;

#[test]
fn keeps_meaningful_words_and_matches_word_forms() {
    let found = terms("What did we decide about the tickets? Who's testing ENG-4012?");

    assert_eq!(
        found,
        ["decid", "ticket", "test", "eng", "4012"]
            .into_iter()
            .map(String::from)
            .collect::<HashSet<_>>()
    );
    assert!(terms("decided").is_subset(&terms("We decide Friday")));
    assert!(terms("classes").contains("class"));
    assert!(terms("class").contains("class"));
}
