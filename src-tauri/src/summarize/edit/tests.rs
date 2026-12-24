use super::*;
use crate::store::NewSummary;

fn with_summary() -> (Store, Summary) {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    let summary = store
        .insert_summary(NewSummary {
            meeting_id: meeting.id,
            upto_ms: 0,
            is_final: true,
            body_markdown: "Ava ships".into(),
            model_id: "m".into(),
        })
        .unwrap();
    (store, summary)
}

#[test]
fn saves_an_edit_as_you_typed_it() {
    let (store, summary) = with_summary();
    let text = "## Next steps\n\n- <b>Ship</b> (Ben)\n";

    let edited = edit_summary(&store, summary.meeting_id, summary.id, text).unwrap();

    assert_eq!(edited.body_markdown, text);
}

#[test]
fn refuses_an_empty_edit() {
    let (store, summary) = with_summary();

    for text in ["", " \n\t "] {
        assert!(matches!(
            edit_summary(&store, summary.meeting_id, summary.id, text),
            Err(EditError::Empty)
        ));
    }

    assert_eq!(
        store.latest_summary(summary.meeting_id).unwrap(),
        Some(summary)
    );
}
