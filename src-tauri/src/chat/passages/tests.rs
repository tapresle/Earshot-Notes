use super::*;

#[test]
fn splits_paragraphs_list_items_and_headings() {
    let notes = "## Launch\nMoving to May 4\nbecause of QA.\n\n- Dana: release notes\n  by Friday\n  - check the date\n1. Draft\n2) Send\n\nClosing thought";

    assert_eq!(
        passages(notes),
        [
            "## Launch",
            "Moving to May 4\nbecause of QA.",
            "- Dana: release notes\n  by Friday",
            "- check the date",
            "1. Draft",
            "2) Send",
            "Closing thought",
        ]
    );
}

#[test]
fn returns_slices_of_the_notes() {
    let notes = "  - first\r\n\n- second  \n";

    let found = passages(notes);

    assert_eq!(found, ["- first", "- second"]);
    for passage in found {
        assert!(notes.contains(passage));
    }
}

#[test]
fn has_none_for_empty_notes() {
    assert!(passages("").is_empty());
    assert!(passages(" \n\n  ").is_empty());
}

#[test]
fn treats_markers_without_a_space_as_text() {
    assert_eq!(passages("#hashtag\n-5 degrees"), ["#hashtag\n-5 degrees"]);
}
