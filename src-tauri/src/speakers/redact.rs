use std::collections::HashMap;
use std::fmt::Write;

use macos_audio::AxNode;

use super::slack::PROFILE_TEMPLATES;
use super::zoom::{TILE_STATES, split_tags};

pub const INTERFACE_PHRASES: &[&str] = &[
    "Zoom",
    "Zoom Meeting",
    "Zoom Workplace",
    "Participants",
    "Participants list",
    "Mute my audio",
    "Unmute my audio",
    "Mute",
    "Unmute",
    "Audio",
    "Video",
    "Start Video",
    "Stop Video",
    "Share Screen",
    "Chat",
    "Reactions",
    "Record",
    "Apps",
    "More",
    "Security",
    "View",
    "Speaker View",
    "Gallery View",
    "Side-by-side: Gallery",
    "Closed caption subtitles",
    "End",
    "Leave",
    "close button",
    "minimize button",
    "full screen button",
    "zoom button",
    "Slack",
    "Huddle",
    "Huddles actions",
    "Leave Huddle",
    "Mute microphone",
    "Unmute microphone",
    "Turn on camera",
    "Turn off camera",
    "Share your screen",
    "Raise hand",
    "Choose sticker",
    "Add reaction",
    "More actions",
    "Gallery",
    "Header",
    "AI notes & transcription: Off",
    "AI notes & transcription: On",
];

const ID_STARTS: &[char] = &['U', 'W', 'C', 'T', 'D', 'G'];

const SCREEN_SUFFIXES: &[&str] = &["'s screen", "'s shared screen"];
const SCREEN_PREFIXES: &[&str] = &["Viewing "];

pub fn redact(nodes: &[AxNode], app: &str, version: &str) -> String {
    let mut placeholders = Placeholders::default();
    let mut out = format!(
        "{app} {}\n",
        if version.is_empty() {
            "(version unknown)"
        } else {
            version
        }
    );
    for node in nodes {
        let _ = write!(out, "{}{}", "  ".repeat(node.depth), node.role);
        if !node.subrole.is_empty() {
            let _ = write!(out, " /{}", node.subrole);
        }
        if !node.identifier.is_empty() {
            let _ = write!(out, " #{}", placeholders.ids(&node.identifier));
        }
        if !node.dom_identifier.is_empty() {
            let _ = write!(out, " id=\"{}\"", placeholders.ids(&node.dom_identifier));
        }
        if !node.dom_classes.is_empty() {
            let classes: Vec<String> = node
                .dom_classes
                .iter()
                .map(|class| placeholders.ids(class))
                .collect();
            let _ = write!(out, " class=\"{}\"", classes.join(" "));
        }
        for (field, text) in [
            ("title", &node.title),
            ("description", &node.description),
            ("value", &node.value),
        ] {
            if !text.is_empty() {
                let _ = write!(out, " {field}=\"{}\"", placeholders.redact(text));
            }
        }
        out.push('\n');
    }
    out
}

fn parts(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut depth, mut start) = (0usize, 0);
    for (at, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 && text[at..].starts_with(", ") => {
                parts.push(&text[start..at]);
                start = at + 2;
            }
            _ => {}
        }
    }
    parts.push(&text[start..]);
    parts
}

fn known(part: &str) -> bool {
    TILE_STATES.contains(&part) || INTERFACE_PHRASES.contains(&part)
}

fn is_id(token: &str) -> bool {
    token.len() >= 8
        && token.starts_with(ID_STARTS)
        && token
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
}

#[derive(Default)]
struct Placeholders {
    seen: HashMap<String, usize>,
    ids: HashMap<String, usize>,
}

impl Placeholders {
    fn redact(&mut self, text: &str) -> String {
        parts(text)
            .into_iter()
            .map(|part| self.part(part))
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn part(&mut self, part: &str) -> String {
        if part.is_empty() || known(part) {
            return part.to_owned();
        }
        let (name, tags) = split_tags(part);
        if !tags.is_empty() {
            return format!("{} ({})", self.placeholder(&name), tags.join(", "));
        }
        for (prefix, suffix) in PROFILE_TEMPLATES {
            if let Some(owner) = part
                .strip_prefix(prefix)
                .and_then(|rest| rest.strip_suffix(suffix))
            {
                return format!("{prefix}{}{suffix}", self.placeholder(owner));
            }
        }
        for suffix in SCREEN_SUFFIXES {
            if let Some(owner) = part.strip_suffix(suffix) {
                let (prefix, owner) = SCREEN_PREFIXES
                    .iter()
                    .find_map(|prefix| owner.strip_prefix(prefix).map(|rest| (*prefix, rest)))
                    .unwrap_or(("", owner));
                return format!("{prefix}{}{suffix}", self.placeholder(owner));
            }
        }
        self.placeholder(part)
    }

    fn ids(&mut self, identifier: &str) -> String {
        let mut out = String::new();
        let mut token = String::new();
        for c in identifier.chars().chain(std::iter::once('\0')) {
            if c == '_' || c == '-' || c == '\0' {
                if is_id(&token) {
                    let next = self.ids.len() + 1;
                    let number = *self.ids.entry(std::mem::take(&mut token)).or_insert(next);
                    let _ = write!(out, "ID{number}");
                } else {
                    out.push_str(&std::mem::take(&mut token));
                }
                if c != '\0' {
                    out.push(c);
                }
            } else {
                token.push(c);
            }
        }
        out
    }

    fn placeholder(&mut self, text: &str) -> String {
        let next = self.seen.len() + 1;
        let number = *self.seen.entry(text.to_owned()).or_insert(next);
        format!("Text {number}")
    }
}

#[cfg(test)]
mod tests;
