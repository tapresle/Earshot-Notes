use super::*;

#[test]
fn writes_you_for_me_as_a_name() {
    assert_eq!(
        you_for_me("Documentation shared by Me was missing a field."),
        "Documentation shared by you was missing a field."
    );
    assert_eq!(
        you_for_me("* Sign the lease by Friday (Me)."),
        "* Sign the lease by Friday (you)."
    );
}

#[test]
fn capitalizes_at_the_start_of_a_sentence_line_or_list_item() {
    assert_eq!(
        you_for_me("## Next steps\n*   Me will write the alert. Me asked why."),
        "## Next steps\n*   You will write the alert. You asked why."
    );
    assert_eq!(you_for_me("1. Me to check"), "1. You to check");
}

#[test]
fn writes_you_for_the_owner_tag_me() {
    assert_eq!(
        you_for_me("Me (me) will sign the lease by Friday."),
        "You (you) will sign the lease by Friday."
    );
}

#[test]
fn leaves_other_words_alone() {
    let text = "Meeting Participants asked me about Mel's memo (meeting notes). ME ONLY (me";
    assert_eq!(you_for_me(text), text);
}

#[test]
fn gives_the_same_text_however_it_streams() {
    let text = "## Billing\n* Me noted the 502 error.\n* Owner (Me)";
    let mut note_taker = NoteTaker::default();
    let mut streamed: String = text
        .chars()
        .map(|c| note_taker.push(&c.to_string()))
        .collect();
    streamed.push_str(&note_taker.finish());

    assert_eq!(streamed, you_for_me(text));
    assert_eq!(
        streamed,
        "## Billing\n* You noted the 502 error.\n* Owner (you)"
    );
}

#[test]
fn holds_back_only_a_word_that_could_still_be_me() {
    let mut note_taker = NoteTaker::default();

    assert_eq!(note_taker.push("Shared by M"), "Shared by ");
    assert_eq!(note_taker.push("e."), "you.");
    assert_eq!(note_taker.push("## No"), "## No");
    assert_eq!(note_taker.push("tes by Me"), "tes by ");
    assert_eq!(note_taker.push("l"), "Mel");
    assert_eq!(note_taker.finish(), "");
}
