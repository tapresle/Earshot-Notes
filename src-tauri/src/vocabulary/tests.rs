use super::*;

fn term(name: &str, heard_as: &[&str]) -> Term {
    Term {
        term: name.into(),
        heard_as: heard_as.iter().map(|h| (*h).into()).collect(),
    }
}

fn ledger() -> Vocabulary {
    Vocabulary::new(vec![
        term("Bluefin Ledger", &["blue fin ledger", "bluefinn ledger"]),
        term("Corvina", &["corvena"]),
    ])
    .unwrap()
}

#[test]
fn corrects_mishearings_in_any_case() {
    assert_eq!(
        ledger().apply("We moved the invoices to Blue Fin Ledger yesterday."),
        "We moved the invoices to Bluefin Ledger yesterday."
    );
    assert_eq!(
        ledger().apply("BLUEFINN LEDGER and corvena."),
        "Bluefin Ledger and Corvina."
    );
}

#[test]
fn matches_whole_words_with_any_spacing() {
    let vocabulary = ledger();

    assert_eq!(vocabulary.apply("blue  fin\tledger's"), "Bluefin Ledger's");
    assert_eq!(vocabulary.apply("corvenas"), "corvenas");
    assert_eq!(vocabulary.apply("blue-fin ledger"), "blue-fin ledger");
    assert_eq!(vocabulary.apply("the blue fin"), "the blue fin");
}

#[test]
fn leaves_text_without_mishearings_untouched() {
    let text = "Nothing to correct here.";

    assert!(matches!(ledger().apply(text), Cow::Borrowed(_)));
    assert!(matches!(
        Vocabulary::default().apply(text),
        Cow::Borrowed(_)
    ));
}

#[test]
fn prefers_the_longest_mishearing() {
    let vocabulary = Vocabulary::new(vec![
        term("Fin", &["fin"]),
        term("Bluefin Ledger", &["blue fin ledger"]),
    ])
    .unwrap();

    assert_eq!(vocabulary.apply("blue fin ledger"), "Bluefin Ledger");
    assert_eq!(vocabulary.apply("a fin"), "a Fin");
}

#[test]
fn lists_terms_as_keywords() {
    assert_eq!(
        ledger().keywords().as_deref(),
        Some("Bluefin Ledger\nCorvina")
    );
    assert_eq!(Vocabulary::default().keywords(), None);
}

#[test]
fn trims_entries_and_drops_empty_mishearings() {
    let vocabulary = Vocabulary::new(vec![term("  Corvina ", &[" corvena ", "  "])]).unwrap();

    assert_eq!(vocabulary.terms(), &[term("Corvina", &["corvena"])]);
}

#[test]
fn refuses_entries_it_cant_use() {
    let long = "x".repeat(MAX_LENGTH + 1);
    let cases = [
        (vec![term(" ", &[])], VocabularyError::EmptyTerm),
        (
            vec![term(&long, &[])],
            VocabularyError::TooLong(long.clone()),
        ),
        (
            vec![term("A\nB", &[])],
            VocabularyError::ControlCharacter("A\nB".into()),
        ),
        (
            vec![term("Corvina", &[]), term("corvina", &[])],
            VocabularyError::DuplicateTerm("corvina".into()),
        ),
        (
            vec![term("Corvina", &["cor-vena"])],
            VocabularyError::UnmatchableHeardAs("cor-vena".into()),
        ),
        (
            vec![term("Corvina", &["corvena"]), term("Corvino", &["Corvena"])],
            VocabularyError::HeardTwice {
                heard: "Corvena".into(),
                first: "Corvina".into(),
                second: "Corvino".into(),
            },
        ),
    ];
    for (terms, expected) in cases {
        assert_eq!(Vocabulary::new(terms), Err(expected));
    }
    let too_many = (0..=MAX_TERMS)
        .map(|i| term(&format!("T{i}"), &[]))
        .collect();
    assert_eq!(
        Vocabulary::new(too_many),
        Err(VocabularyError::TooManyTerms)
    );
    let heard: Vec<String> = (0..=MAX_HEARD_AS).map(|i| format!("h{i}")).collect();
    let heard: Vec<&str> = heard.iter().map(String::as_str).collect();
    assert_eq!(
        Vocabulary::new(vec![term("Corvina", &heard)]),
        Err(VocabularyError::TooManyHeardAs("Corvina".into()))
    );
}

#[test]
fn adds_a_mishearing_to_a_new_or_a_known_term() {
    let vocabulary = ledger();

    let known = vocabulary.with_mishearing("Corvina", "cora vina").unwrap();
    let new = vocabulary.with_mishearing("Dana", "data").unwrap();

    assert_eq!(
        known.terms(),
        [
            term("Bluefin Ledger", &["blue fin ledger", "bluefinn ledger"]),
            term("Corvina", &["corvena", "cora vina"]),
        ]
    );
    assert_eq!(new.terms().last(), Some(&term("Dana", &["data"])));
    assert_eq!(new.apply("Ask data"), "Ask Dana");
}

#[test]
fn refuses_a_mishearing_past_a_limit_or_against_another_entry() {
    let full = Vocabulary::new(
        (0..MAX_TERMS)
            .map(|i| term(&format!("T{i}"), &[]))
            .collect(),
    );
    let heard: Vec<String> = (0..MAX_HEARD_AS).map(|i| format!("h{i}")).collect();
    let crowded = Vocabulary::new(vec![Term {
        term: "Corvina".into(),
        heard_as: heard,
    }]);

    assert_eq!(
        full.unwrap().with_mishearing("Dana", "data"),
        Err(VocabularyError::TooManyTerms)
    );
    assert_eq!(
        crowded.unwrap().with_mishearing("Corvina", "cora vina"),
        Err(VocabularyError::TooManyHeardAs("Corvina".into()))
    );
    assert_eq!(
        ledger().with_mishearing("Dana", "corvena"),
        Err(VocabularyError::HeardTwice {
            heard: "corvena".into(),
            first: "Corvina".into(),
            second: "Dana".into(),
        })
    );
    assert_eq!(
        ledger().with_mishearing("CORVINA", "cora vina"),
        Err(VocabularyError::SpelledDifferently {
            term: "CORVINA".into(),
            existing: "Corvina".into(),
        })
    );
}
