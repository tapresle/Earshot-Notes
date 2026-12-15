use std::collections::{HashMap, HashSet};

use crate::store::{VoiceLabel, VoiceLine};

const AUTOMATIC_PREFIX: &str = "Speaker ";
const MIN_NAMED_LINES: usize = 2;

pub fn is_automatic(label: &str) -> bool {
    label
        .strip_prefix(AUTOMATIC_PREFIX)
        .is_some_and(|number| number.parse::<u32>().is_ok())
}

pub fn label_groups(lines: &[VoiceLine], groups: &[usize]) -> Vec<VoiceLabel> {
    let group_count = groups.iter().max().map_or(0, |last| last + 1);
    let mut votes: Vec<HashMap<&str, usize>> = vec![HashMap::new(); group_count];
    for (line, &group) in lines.iter().zip(groups) {
        if let Some(name) = name_of(line) {
            *votes[group].entry(name).or_default() += 1;
        }
    }
    let names: Vec<Option<&str>> = votes.iter().map(majority).collect();
    let taken: HashSet<&str> = lines
        .iter()
        .filter(|line| has_fixed_name(line))
        .filter_map(|line| line.speaker.as_deref())
        .chain(names.iter().flatten().copied())
        .collect();
    let mut group_labels: Vec<Option<String>> = vec![None; group_count];
    let mut next = 0;
    for (line, &group) in lines.iter().zip(groups) {
        if has_fixed_name(line) || group_labels[group].is_some() {
            continue;
        }
        group_labels[group] = Some(match names[group] {
            Some(name) => name.to_owned(),
            None => loop {
                next += 1;
                let label = format!("{AUTOMATIC_PREFIX}{next}");
                if !taken.contains(label.as_str()) {
                    break label;
                }
            },
        });
    }
    lines
        .iter()
        .zip(groups)
        .filter(|(line, _)| !has_fixed_name(line))
        .filter_map(|(line, &group)| {
            Some(VoiceLabel {
                segment_id: line.segment_id,
                group: group as i64,
                label: group_labels[group].clone()?,
            })
        })
        .collect()
}

fn has_fixed_name(line: &VoiceLine) -> bool {
    line.voice_group.is_none() && line.speaker.is_some()
}

fn name_of(line: &VoiceLine) -> Option<&str> {
    line.speaker
        .as_deref()
        .filter(|name| has_fixed_name(line) || !is_automatic(name))
}

fn majority<'a>(votes: &HashMap<&'a str, usize>) -> Option<&'a str> {
    let named: usize = votes.values().sum();
    let (name, count) = votes
        .iter()
        .max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0)))?;
    (named >= MIN_NAMED_LINES && count * 2 > named).then_some(*name)
}

#[cfg(test)]
mod tests {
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
        label_groups(lines, groups)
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
}
