use super::*;

fn line(segment_id: i64, speaker: Option<&str>, voice_group: Option<i64>) -> VoiceLine {
    VoiceLine {
        segment_id,
        speaker: speaker.map(str::to_owned),
        voice_group,
        embedding: Vec::new(),
    }
}

fn labels(lines: &[VoiceLine], groups: &[usize]) -> Vec<(i64, String)> {
    labels_beside(lines, groups, &[])
}

fn labels_beside(
    lines: &[VoiceLine],
    groups: &[usize],
    other_names: &[&str],
) -> Vec<(i64, String)> {
    let other_names = other_names.iter().map(|&name| name.to_owned()).collect();
    label_groups(lines, groups, &other_names)
        .into_iter()
        .map(|l| (l.segment_id, l.label))
        .collect()
}

#[test]
fn recognizes_only_its_own_numbered_labels() {
    assert!(is_automatic("Speaker 1"));
    assert!(is_automatic("Speaker 12"));
    assert!(!is_automatic("Speaker"));
    assert!(!is_automatic("Speaker One"));
    assert!(!is_automatic("Ava Stone"));
}

#[test]
fn numbers_unnamed_groups_in_order_of_first_appearance() {
    let lines = [
        line(1, None, None),
        line(2, None, None),
        line(3, None, None),
    ];
    assert_eq!(
        labels(&lines, &[1, 0, 1]),
        vec![
            (1, "Speaker 1".into()),
            (2, "Speaker 2".into()),
            (3, "Speaker 1".into())
        ]
    );
}

#[test]
fn gives_a_group_the_name_most_of_its_named_lines_have() {
    let lines = [
        line(1, Some("Ava Stone"), None),
        line(2, Some("Ava Stone"), None),
        line(3, Some("Ben Ruiz"), None),
        line(4, None, None),
    ];
    assert_eq!(labels(&lines, &[0, 0, 0, 0]), vec![(4, "Ava Stone".into())]);
}

#[test]
fn needs_more_than_half_of_the_named_lines() {
    let lines = [
        line(1, Some("Ava Stone"), None),
        line(2, Some("Ben Ruiz"), None),
        line(3, None, None),
    ];
    assert_eq!(labels(&lines, &[0, 0, 0]), vec![(3, "Speaker 1".into())]);
}

#[test]
fn needs_at_least_two_named_lines() {
    let lines = [line(1, Some("Ava Stone"), None), line(2, None, None)];
    assert_eq!(labels(&lines, &[0, 0]), vec![(2, "Speaker 1".into())]);
}

#[test]
fn numbers_skip_groups_that_take_a_name() {
    let lines = [
        line(1, Some("Ava Stone"), None),
        line(2, Some("Ava Stone"), None),
        line(3, None, None),
        line(4, None, None),
    ];
    assert_eq!(
        labels(&lines, &[0, 0, 1, 0]),
        vec![(3, "Speaker 1".into()), (4, "Ava Stone".into())]
    );
}

#[test]
fn carries_a_rename_forward_but_not_an_old_number() {
    let lines = [
        line(1, Some("Cy Park"), Some(0)),
        line(2, Some("Cy Park"), Some(0)),
        line(3, None, None),
        line(4, Some("Speaker 2"), Some(1)),
        line(5, Some("Speaker 2"), Some(1)),
        line(6, None, None),
    ];
    assert_eq!(
        labels(&lines, &[0, 0, 0, 1, 1, 1]),
        vec![
            (1, "Cy Park".into()),
            (2, "Cy Park".into()),
            (3, "Cy Park".into()),
            (4, "Speaker 1".into()),
            (5, "Speaker 1".into()),
            (6, "Speaker 1".into())
        ]
    );
}

#[test]
fn counts_a_call_app_name_that_looks_like_a_number() {
    let lines = [
        line(1, Some("Speaker 4"), None),
        line(2, Some("Speaker 4"), None),
        line(3, None, None),
    ];
    assert_eq!(labels(&lines, &[0, 0, 0]), vec![(3, "Speaker 4".into())]);
}

#[test]
fn skips_numbers_that_are_names_already() {
    let lines = [
        line(1, Some("Speaker 1"), None),
        line(2, None, None),
        line(3, None, None),
    ];
    assert_eq!(
        labels(&lines, &[0, 1, 2]),
        vec![(2, "Speaker 2".into()), (3, "Speaker 3".into())]
    );
}

#[test]
fn skips_numbers_of_lines_that_have_no_voiceprint() {
    let lines = [line(1, None, None), line(2, None, None)];
    assert_eq!(
        labels_beside(&lines, &[0, 1], &["Speaker 1", "Ava Stone"]),
        vec![(1, "Speaker 2".into()), (2, "Speaker 3".into())]
    );
}
