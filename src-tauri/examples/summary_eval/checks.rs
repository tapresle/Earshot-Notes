use serde::{Deserialize, Serialize};

use super::fixture::contains_any;

const PROMPT_EXAMPLES: &[&str] = &[
    "Dana",
    "Lindgren",
    "Lindgrin",
    "export job",
    "empty folders",
    "lunar rover",
    "Moon",
    "dragon",
];

#[derive(Deserialize)]
pub struct Group {
    pub heading: Option<String>,
    pub expect: Vec<String>,
}

#[derive(Serialize)]
pub struct Landing {
    pub specific: String,
    pub headings: Vec<String>,
}

pub fn missing(text: &str, expected: &[String]) -> Vec<String> {
    expected
        .iter()
        .filter(|entry| !contains_any(text, entry))
        .cloned()
        .collect()
}

pub fn forbidden(notes: &str, forbid: &[String], fixture_text: &str) -> Vec<String> {
    let listed = forbid
        .iter()
        .filter(|entry| contains_any(notes, entry))
        .cloned();
    let copied = PROMPT_EXAMPLES
        .iter()
        .filter(|example| !contains_any(fixture_text, example) && contains_any(notes, example))
        .map(|example| format!("{example} (a prompt example)"));
    listed.chain(copied).collect()
}

pub fn invented_tickets(notes: &str, fixture_text: &str) -> Vec<String> {
    let real = tickets(fixture_text);
    tickets(notes)
        .into_iter()
        .filter(|ticket| !real.contains(ticket))
        .collect()
}

pub fn landed(notes: &str, expected: &[String]) -> Vec<Landing> {
    expected
        .iter()
        .map(|specific| Landing {
            specific: specific.clone(),
            headings: landings(notes, specific),
        })
        .collect()
}

pub fn groups_apart(notes: &str, together: &[Group]) -> Vec<String> {
    let sections = sections(notes);
    together
        .iter()
        .filter(|group| !sections.iter().any(|section| section.holds(group)))
        .map(|group| {
            format!(
                "{} under {}",
                group.expect.join(", "),
                group.heading.as_deref().unwrap_or("one heading")
            )
        })
        .collect()
}

pub fn me_as_name(notes: &str) -> usize {
    notes
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| *word == "Me")
        .count()
}

fn tickets(text: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for word in text.split(|c: char| !c.is_ascii_alphanumeric() && c != '-') {
        let Some((key, number)) = word.split_once('-') else {
            continue;
        };
        let is_ticket = key.len() >= 2
            && key.starts_with(|c: char| c.is_ascii_uppercase())
            && key
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
            && !number.is_empty()
            && number.chars().all(|c| c.is_ascii_digit());
        if is_ticket && !found.iter().any(|t| t == word) {
            found.push(word.to_owned());
        }
    }
    found
}

fn heading(line: &str) -> Option<(usize, &str)> {
    let line = line.trim_start();
    let level = line.chars().take_while(|c| *c == '#').count();
    let text = line[level..].strip_prefix(' ')?;
    (level > 0).then(|| (level, text.trim()))
}

fn landings(notes: &str, specific: &str) -> Vec<String> {
    let mut current = "";
    let mut found: Vec<String> = Vec::new();
    for line in notes.lines() {
        if let Some((_, text)) = heading(line) {
            current = text;
        }
        if contains_any(line, specific) && !found.iter().any(|h| h == current) {
            found.push(current.to_owned());
        }
    }
    found
}

struct Section {
    heading: String,
    text: String,
}

impl Section {
    fn holds(&self, group: &Group) -> bool {
        group
            .heading
            .as_deref()
            .is_none_or(|h| contains_any(&self.heading, h))
            && group.expect.iter().all(|e| contains_any(&self.text, e))
    }
}

fn sections(notes: &str) -> Vec<Section> {
    let lines: Vec<&str> = notes.lines().collect();
    lines
        .iter()
        .enumerate()
        .filter_map(|(start, line)| {
            let (level, text) = heading(line)?;
            let end = lines[start + 1..]
                .iter()
                .position(|l| heading(l).is_some_and(|(other, _)| other <= level))
                .map_or(lines.len(), |offset| start + 1 + offset);
            Some(Section {
                heading: text.to_owned(),
                text: lines[start..end].join("\n"),
            })
        })
        .collect()
}

#[cfg(test)]
#[path = "checks/tests.rs"]
mod tests;
