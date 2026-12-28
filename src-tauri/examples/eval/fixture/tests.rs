use super::*;

fn meeting() -> Vec<Segment> {
    (0..40)
        .map(|i| {
            Segment::Plain(
                if i % 2 == 0 { Source::Me } else { Source::Them },
                i * 5000,
                format!("Line number {i} says something long enough to split in two pieces."),
            )
        })
        .collect()
}

#[test]
fn named_lines_keep_their_speaker_through_noise() {
    let named_lines: Vec<String> = (0..12)
            .map(|i| {
                format!(
                    r#"["them", {}, "Search is complaint number {i} from customers this quarter.", "Marisol Ortega"]"#,
                    i * 5000
                )
            })
            .collect();
    let json = format!(r#"[{}, ["me", 60000, "Agreed."]]"#, named_lines.join(", "));
    let segments: Vec<Segment> = serde_json::from_str(&json).unwrap();

    let lines = prepared(&segments, 0, true);
    let transcript = transcript(&lines);

    let named: Vec<&str> = transcript
        .iter()
        .filter(|s| s.source == Source::Them && lines[s.id as usize].origin.is_some())
        .map(|s| s.speaker_label())
        .collect();
    assert!(named.len() >= 12, "{named:?}");
    assert!(
        named.iter().all(|label| *label == "Marisol Ortega"),
        "{named:?}"
    );
    let me: Vec<&TranscriptSegment> = transcript
        .iter()
        .filter(|s| s.source == Source::Me)
        .collect();
    assert!(me.len() > 1, "the noise adds at least one echo");
    assert!(me.iter().all(|s| s.speaker.is_none()), "{me:?}");
}

#[test]
fn padding_and_noise_keep_each_fixture_line_s_origin() {
    let lines = prepared(&meeting(), 20, true);

    for line in &lines {
        if let Some(origin) = line.origin {
            let number = format!("number {origin} ");
            assert!(
                line.text.contains(&number) || !line.text.contains("number"),
                "{line:?}"
            );
        }
    }
    let origins: std::collections::BTreeSet<usize> =
        lines.iter().filter_map(|l| l.origin).collect();
    assert_eq!(origins.len(), 40);
    assert!(lines.iter().any(|l| l.origin.is_none()));
}

#[test]
fn padding_adds_status_lines_with_no_origin() {
    let lines = prepared(&meeting(), 20, false);

    assert_eq!(lines.len(), 40 + 4 * 50);
    assert_eq!(lines.iter().filter(|l| l.origin.is_some()).count(), 40);
}
