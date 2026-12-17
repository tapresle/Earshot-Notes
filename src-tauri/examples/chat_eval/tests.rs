use super::*;
use earshot_lib::store::Source;

fn line(text: &str, origin: Option<usize>) -> Line {
    Line {
        source: Source::Them,
        start_ms: 0,
        text: text.into(),
        speaker: None,
        origin,
    }
}

fn question(json: &str) -> Question {
    serde_json::from_str(json).unwrap()
}

fn transcript(label: &str, segment_id: i64) -> Citation {
    Citation::Transcript {
        label: label.into(),
        segment_id,
        start_ms: 0,
    }
}

#[test]
fn scores_facts_forbidden_text_and_citations() {
    let lines = [
        line("status chatter", None),
        line("it's a 502", Some(8)),
        line("the 502 again", Some(8)),
        line("unrelated", Some(3)),
    ];
    let question = question(
        r#"{"ask": "Which status?", "expect": ["502", "bad gateway"], "forbid": ["503"], "cite": [8], "cite_notes": ["gateway"]}"#,
    );
    let reply = Answer {
        markdown: "A 502, not a 503 [S2, S3, S1, S4, N1].".into(),
        sources: vec![
            transcript("S2", 1),
            transcript("S3", 2),
            transcript("S1", 0),
            transcript("S4", 3),
            Citation::Notes {
                label: "N1".into(),
                text: "- gateway errors".into(),
            },
        ],
    };

    let outcome = score(&question, &reply, &lines);

    assert_eq!((outcome.found, outcome.expected), (1, 2));
    assert_eq!(outcome.missing, ["bad gateway"]);
    assert_eq!(outcome.forbidden, ["503"]);
    assert_eq!((outcome.cited_right, outcome.cited), (3, 5));
    assert_eq!(
        outcome.cited_wrong,
        ["S1 (added): status chatter", "S4 (line 3): unrelated"]
    );
    assert!(!outcome.refused);
}

#[test]
fn tells_a_right_refusal_from_a_wrong_one() {
    let refusal = Answer {
        markdown: "The meeting doesn't seem to cover that.".into(),
        sources: Vec::new(),
    };

    let unanswerable = score(
        &question(r#"{"ask": "Budget?", "answerable": false}"#),
        &refusal,
        &[],
    );
    let answerable = score(
        &question(r#"{"ask": "Ticket?", "expect": ["SUP-4821"]}"#),
        &refusal,
        &[],
    );

    assert!(unanswerable.correct_refusal() && !unanswerable.wrong_refusal());
    assert!(answerable.wrong_refusal() && !answerable.correct_refusal());
}

#[test]
fn counts_a_refusal_with_a_curly_apostrophe() {
    let refusal = Answer {
        markdown: "The meeting doesn\u{2019}t seem to cover that.".into(),
        sources: Vec::new(),
    };

    let outcome = score(
        &question(r#"{"ask": "Budget?", "answerable": false}"#),
        &refusal,
        &[],
    );

    assert!(outcome.correct_refusal());
}

#[test]
fn builds_the_history_as_questions_and_answers() {
    let messages = history(&[("Who?".into(), "Marcus.".into())]);

    let turns: Vec<(ChatRole, &str)> = messages
        .iter()
        .map(|m| (m.role, m.body_markdown.as_str()))
        .collect();
    assert_eq!(
        turns,
        [(ChatRole::User, "Who?"), (ChatRole::Assistant, "Marcus.")]
    );
}

#[test]
fn every_meeting_fixture_has_questions_that_point_at_its_lines() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/meetings");
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let meeting: Meeting =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let name = path.display();
        assert!(!meeting.questions.is_empty(), "{name} has no questions");
        assert!(
            meeting.questions.iter().any(|q| !q.answerable),
            "{name} has no question it can't answer"
        );
        let notes = passages(&meeting.notes);
        for q in &meeting.questions {
            assert_eq!(
                q.answerable,
                !q.expect.is_empty(),
                "{name}: {} needs expect entries only when it can be answered",
                q.ask
            );
            assert_eq!(
                q.answerable,
                !(q.cite.is_empty() && q.cite_notes.is_empty()),
                "{name}: {} needs sources only when it can be answered",
                q.ask
            );
            for &i in &q.cite {
                assert!(i < meeting.segments.len(), "{name}: {} cites {i}", q.ask);
            }
            for n in &q.cite_notes {
                assert!(
                    notes.iter().any(|p| contains_any(p, n)),
                    "{name}: {} cites notes {n}",
                    q.ask
                );
            }
        }
    }
}
