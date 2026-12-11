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
            let _ = write!(out, " #{}", node.identifier);
        }
        if !node.dom_identifier.is_empty() {
            let _ = write!(out, " id=\"{}\"", placeholders.ids(&node.dom_identifier));
        }
        if !node.dom_classes.is_empty() {
            let _ = write!(out, " class=\"{}\"", node.dom_classes.join(" "));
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
mod tests {
    use super::*;
    use crate::speakers::zoom::tests::node;

    fn tree() -> Vec<AxNode> {
        vec![
            AxNode {
                title: "Quarterly planning with Ava".into(),
                subrole: "AXStandardWindow".into(),
                ..node(0, "AXWindow", "zm.meeting.window.main", "")
            },
            node(
                1,
                "AXTabGroup",
                "",
                "Ava Stone, Computer audio unmuted, Video off, active speaker",
            ),
            node(
                1,
                "AXTabGroup",
                "",
                "Stone, Ben, Computer audio muted, Video on",
            ),
            node(1, "AXOutline", "", "Participants list"),
            node(2, "AXRow", "", "Ava Stone (Host)"),
            node(2, "AXRow", "", "Dee Lam (Host, me)"),
            node(1, "AXStaticText", "", "Viewing Ava Stone's screen"),
            AxNode {
                value: "Can you see my slides?".into(),
                ..node(1, "AXTextArea", "", "")
            },
            node(1, "AXButton", "", "Mute my audio"),
        ]
    }

    #[test]
    fn keeps_the_structure_and_known_phrases() {
        let text = redact(&tree(), "Zoom", "7.1.9");

        assert_eq!(
            text,
            "Zoom 7.1.9\n\
             AXWindow /AXStandardWindow #zm.meeting.window.main title=\"Text 1\"\n  \
             AXTabGroup description=\"Text 2, Computer audio unmuted, Video off, active speaker\"\n  \
             AXTabGroup description=\"Text 3, Text 4, Computer audio muted, Video on\"\n  \
             AXOutline description=\"Participants list\"\n    \
             AXRow description=\"Text 2 (Host)\"\n    \
             AXRow description=\"Text 5 (Host, me)\"\n  \
             AXStaticText description=\"Viewing Text 2's screen\"\n  \
             AXTextArea value=\"Text 6\"\n  \
             AXButton description=\"Mute my audio\"\n"
        );
    }

    #[test]
    fn leaves_no_names_topic_or_chat() {
        let text = redact(&tree(), "Zoom", "7.1.9");

        for private in ["Ava", "Stone", "Ben", "Dee", "Lam", "Quarterly", "slides"] {
            assert!(!text.contains(private), "{private} in {text}");
        }
    }

    #[test]
    fn splits_only_on_commas_outside_parentheses() {
        assert_eq!(
            parts("Dee Lam (Host, me), Video on"),
            vec!["Dee Lam (Host, me)", "Video on"]
        );
        assert_eq!(parts(""), vec![""]);
    }

    fn slack_tree() -> Vec<AxNode> {
        use crate::speakers::slack::tests::el;
        vec![
            el(0, "AXWindow", "", "", ""),
            el(
                1,
                "AXGroup",
                "",
                "p-view_contents p-view_contents--huddle",
                "",
            ),
            el(
                2,
                "AXCell",
                "huddle-grid-gridcell-self_U01AAAAAAA",
                "p-huddle_peer_tile",
                "View Dee Lam's profile",
            ),
            el(
                2,
                "AXCell",
                "huddle-grid-gridcell-U02BBBBBBB",
                "p-huddle_peer_tile",
                "View Ava Stone’s profile",
            ),
            el(
                3,
                "AXGroup",
                "",
                "p-huddle_peer_tile__overlay--active_speaker",
                "",
            ),
            el(2, "AXGroup", "channel-C0123ABCDE", "", ""),
            el(2, "AXButton", "", "", "Mute microphone"),
        ]
    }

    #[test]
    fn keeps_the_html_classes_and_hides_slack_ids() {
        let text = redact(&slack_tree(), "Slack", "4.53.292");

        assert_eq!(
            text,
            "Slack 4.53.292\n\
             AXWindow\n  \
             AXGroup class=\"p-view_contents p-view_contents--huddle\"\n    \
             AXCell id=\"huddle-grid-gridcell-self_ID1\" class=\"p-huddle_peer_tile\" description=\"View Text 1's profile\"\n    \
             AXCell id=\"huddle-grid-gridcell-ID2\" class=\"p-huddle_peer_tile\" description=\"View Text 2’s profile\"\n      \
             AXGroup class=\"p-huddle_peer_tile__overlay--active_speaker\"\n    \
             AXGroup id=\"channel-ID3\"\n    \
             AXButton description=\"Mute microphone\"\n"
        );
    }

    #[test]
    fn says_when_the_version_is_unknown() {
        assert_eq!(redact(&[], "Zoom", ""), "Zoom (version unknown)\n");
    }
}
