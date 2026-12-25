use super::*;
use crate::store::Source;
use crate::store::{NewExchange, NewSegment, NewSummary};

fn seeded() -> (Store, i64, i64) {
    let store = Store::open_in_memory().unwrap();
    let a = store.create_meeting("Alpha").unwrap().id;
    let b = store.create_meeting("Beta").unwrap().id;
    store.update_notes(a, "- alpha notes").unwrap();
    for (meeting_id, start_ms, text) in
        [(a, 2000, "second"), (a, 1000, "first"), (b, 0, "beta line")]
    {
        store
            .insert_segment(NewSegment {
                meeting_id,
                source: Source::Me,
                start_ms,
                end_ms: start_ms + 500,
                text: text.into(),
                language: None,
                speaker: None,
            })
            .unwrap();
    }
    for body in ["older", "newest"] {
        store
            .insert_summary(NewSummary {
                meeting_id: a,
                upto_ms: 2500,
                is_final: true,
                body_markdown: body.into(),
                model_id: "m".into(),
            })
            .unwrap();
    }
    store
        .insert_chat_exchange(NewExchange {
            meeting_id: a,
            question: "When?".into(),
            answer_markdown: "Friday.".into(),
            sources: Vec::new(),
            model_id: "m".into(),
        })
        .unwrap();
    (store, a, b)
}

#[test]
fn loads_the_marks_of_each_meeting() {
    let (store, a, b) = seeded();
    store.insert_mark(b, 400).unwrap();
    store.insert_mark(a, 2_200).unwrap();

    let meetings = store.export_meetings(None).unwrap();

    assert_eq!(meetings[0].marks, store.list_marks(a).unwrap());
    assert_eq!(meetings[1].marks, store.list_marks(b).unwrap());
    assert_eq!(meetings[0].marks.len(), 1);
    assert_eq!(meetings[1].marks.len(), 1);
}

#[test]
fn loads_every_meeting_with_its_transcript_and_latest_summary() {
    let (store, a, b) = seeded();

    let meetings = store.export_meetings(None).unwrap();

    assert_eq!(meetings.len(), 2);
    let alpha = &meetings[0];
    assert_eq!(alpha.meeting.id, a);
    assert_eq!(alpha.notes_markdown, "- alpha notes");
    let texts: Vec<&str> = alpha.segments.iter().map(|s| s.text.as_str()).collect();
    assert_eq!(texts, vec!["first", "second"]);
    assert_eq!(alpha.summary.as_ref().unwrap().body_markdown, "newest");
    assert_eq!(meetings[1].meeting.id, b);
    assert_eq!(meetings[1].summary, None);
    let chat: Vec<&str> = alpha
        .chat
        .iter()
        .map(|m| m.body_markdown.as_str())
        .collect();
    assert_eq!(chat, vec!["When?", "Friday."]);
    assert!(meetings[1].chat.is_empty());
}

#[test]
fn loads_only_the_requested_meetings() {
    let (store, _, b) = seeded();

    let meetings = store.export_meetings(Some(&[b, 999])).unwrap();

    assert_eq!(meetings.len(), 1);
    assert_eq!(meetings[0].meeting.id, b);
    assert_eq!(meetings[0].segments.len(), 1);
}

#[test]
fn loads_nothing_for_an_empty_selection() {
    let (store, _, _) = seeded();

    assert!(store.export_meetings(Some(&[])).unwrap().is_empty());
}
