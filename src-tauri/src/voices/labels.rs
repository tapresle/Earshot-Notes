use std::collections::{HashMap, HashSet};

use crate::store::{VoiceLabel, VoiceLine};

const AUTOMATIC_PREFIX: &str = "Speaker ";
const MIN_NAMED_LINES: usize = 2;

pub fn is_automatic(label: &str) -> bool {
    label
        .strip_prefix(AUTOMATIC_PREFIX)
        .is_some_and(|number| number.parse::<u32>().is_ok())
}

pub fn label_groups(
    lines: &[VoiceLine],
    groups: &[usize],
    other_names: &HashSet<String>,
) -> Vec<VoiceLabel> {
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
        .chain(other_names.iter().map(String::as_str))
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
mod tests;
