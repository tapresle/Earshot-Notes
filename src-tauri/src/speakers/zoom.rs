use std::collections::BTreeSet;

use macos_audio::AxNode;

pub const BUNDLE_ID: &str = "us.zoom.xos";
pub const MEETING_WINDOW: &str = "zm.meeting.window.main";

pub const ACTIVE: &str = "active speaker";
pub const MUTED: &[&str] = &[
    "Computer audio muted",
    "Phone audio muted",
    "No audio connected",
];
pub const TILE_STATES: &[&str] = &[
    "Computer audio unmuted",
    "Computer audio muted",
    "Phone audio unmuted",
    "Phone audio muted",
    "No audio connected",
    "Video on",
    "Video off",
    ACTIVE,
];
pub const SELF_TAG: &str = "me";
pub const PARTICIPANT_TAGS: &[&str] = &[SELF_TAG, "Host", "Co-host", "Guest"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Speaking {
    Other(String),
    Me,
    Nobody,
    Unclear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Unreadable {
    NoMeetingWindow,
    NoTiles,
}

impl Unreadable {
    pub fn reason(self) -> &'static str {
        match self {
            Unreadable::NoMeetingWindow => "no meeting window",
            Unreadable::NoTiles => "no video tiles in the meeting window",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Tile {
    name: String,
    is_me: bool,
    muted: bool,
    active: bool,
}

pub fn read(nodes: &[AxNode]) -> Result<Speaking, Unreadable> {
    let window = meeting_window(nodes).ok_or(Unreadable::NoMeetingWindow)?;
    let tiles: Vec<Tile> = window
        .iter()
        .filter_map(|node| tile(&node.description))
        .collect();
    if tiles.is_empty() {
        return Err(Unreadable::NoTiles);
    }
    let rows: Vec<(String, bool)> = window
        .iter()
        .filter(|node| !is_tile(&node.description))
        .flat_map(|node| [&node.title, &node.description, &node.value])
        .filter_map(|text| participant_row(text))
        .collect();
    Ok(speaking(&tiles, &rows))
}

fn speaking(tiles: &[Tile], rows: &[(String, bool)]) -> Speaking {
    let me = tiles
        .iter()
        .find(|tile| tile.is_me)
        .map(|tile| tile.name.as_str())
        .or_else(|| {
            rows.iter()
                .find(|(_, is_me)| *is_me)
                .map(|(name, _)| name.as_str())
        });
    let shared = |name: &str| rows.iter().filter(|(row, _)| row == name).count() > 1;
    let active: BTreeSet<&str> = tiles
        .iter()
        .filter(|tile| tile.active && !tile.muted)
        .map(|tile| tile.name.as_str())
        .collect();
    let named = |name: &str| {
        if Some(name) == me {
            Speaking::Me
        } else if shared(name) {
            Speaking::Unclear
        } else {
            Speaking::Other(name.to_owned())
        }
    };
    match active.len() {
        0 => {
            let everyone: BTreeSet<&str> = tiles.iter().map(|tile| tile.name.as_str()).collect();
            match (me, everyone.len()) {
                (Some(me), 2) if everyone.contains(me) => everyone
                    .into_iter()
                    .find(|name| *name != me)
                    .map_or(Speaking::Nobody, named),
                _ => Speaking::Nobody,
            }
        }
        1 => active.into_iter().next().map_or(Speaking::Nobody, named),
        _ => Speaking::Unclear,
    }
}

pub fn meeting_window(nodes: &[AxNode]) -> Option<&[AxNode]> {
    let start = nodes
        .iter()
        .position(|node| node.depth == 0 && node.identifier == MEETING_WINDOW)?;
    let end = nodes[start + 1..]
        .iter()
        .position(|node| node.depth == 0)
        .map_or(nodes.len(), |offset| start + 1 + offset);
    Some(&nodes[start..end])
}

fn is_tile(description: &str) -> bool {
    tile(description).is_some()
}

fn tile(description: &str) -> Option<Tile> {
    let mut parts: Vec<&str> = description.split(", ").collect();
    let mut states = Vec::new();
    while let Some(last) = parts.last()
        && TILE_STATES.contains(last)
    {
        states.push(*last);
        parts.pop();
    }
    if states.is_empty() || parts.is_empty() {
        return None;
    }
    let (name, tags) = split_tags(&parts.join(", "));
    if name.is_empty() {
        return None;
    }
    Some(Tile {
        is_me: tags.contains(&SELF_TAG),
        muted: states.iter().any(|state| MUTED.contains(state)),
        active: states.contains(&ACTIVE),
        name,
    })
}

fn participant_row(text: &str) -> Option<(String, bool)> {
    let (name, tags) = split_tags(text);
    (!tags.is_empty() && !name.is_empty()).then(|| (name, tags.contains(&SELF_TAG)))
}

pub fn split_tags(text: &str) -> (String, Vec<&'static str>) {
    let trimmed = text.trim();
    let Some(inner) = trimmed
        .strip_suffix(')')
        .and_then(|rest| rest.rfind(" (").map(|at| (&rest[..at], &rest[at + 2..])))
    else {
        return (trimmed.to_owned(), Vec::new());
    };
    let (name, list) = inner;
    let tags: Option<Vec<&'static str>> = list
        .split(", ")
        .map(|tag| PARTICIPANT_TAGS.iter().copied().find(|known| *known == tag))
        .collect();
    match tags {
        Some(tags) if !tags.is_empty() => (name.trim().to_owned(), tags),
        _ => (trimmed.to_owned(), Vec::new()),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn node(depth: usize, role: &str, identifier: &str, description: &str) -> AxNode {
        AxNode {
            depth,
            role: role.into(),
            identifier: identifier.into(),
            description: description.into(),
            ..AxNode::default()
        }
    }

    pub fn window(tiles: &[&str]) -> Vec<AxNode> {
        let mut nodes = vec![node(0, "AXWindow", MEETING_WINDOW, "")];
        nodes.extend(tiles.iter().map(|d| node(1, "AXTabGroup", "", d)));
        nodes
    }

    #[test]
    fn names_the_one_active_speaker() {
        let nodes = window(&[
            "Ava Stone, Computer audio unmuted, Video off, active speaker",
            "Ben Ito, Computer audio muted, Video on",
            "Cy Park, Computer audio unmuted, Video off",
        ]);

        assert_eq!(read(&nodes), Ok(Speaking::Other("Ava Stone".into())));
    }

    #[test]
    fn keeps_a_comma_inside_a_name() {
        let nodes = window(&["Stone, Ava, Computer audio unmuted, Video on, active speaker"]);

        assert_eq!(read(&nodes), Ok(Speaking::Other("Stone, Ava".into())));
    }

    #[test]
    fn ignores_the_marker_on_a_muted_tile() {
        let nodes = window(&[
            "Ava Stone, Computer audio muted, Video off, active speaker",
            "Ben Ito, Computer audio unmuted, Video on",
            "Cy Park, Computer audio unmuted, Video off",
        ]);

        assert_eq!(read(&nodes), Ok(Speaking::Nobody));
    }

    #[test]
    fn is_unclear_when_two_people_are_marked() {
        let nodes = window(&[
            "Ava Stone, Computer audio unmuted, Video off, active speaker",
            "Ben Ito, Computer audio unmuted, Video on, active speaker",
        ]);

        assert_eq!(read(&nodes), Ok(Speaking::Unclear));
    }

    #[test]
    fn counts_one_person_shown_twice_as_one_speaker() {
        let nodes = window(&[
            "Ava Stone, Computer audio unmuted, Video on, active speaker",
            "Ava Stone, Computer audio unmuted, Video on, active speaker",
            "Ben Ito, Computer audio unmuted, Video on",
        ]);

        assert_eq!(read(&nodes), Ok(Speaking::Other("Ava Stone".into())));
    }

    #[test]
    fn reports_you_when_you_are_marked() {
        let nodes = window(&[
            "Dee Lam (me), Computer audio unmuted, Video on, active speaker",
            "Ben Ito, Computer audio unmuted, Video on",
            "Cy Park, Computer audio unmuted, Video off",
        ]);

        assert_eq!(read(&nodes), Ok(Speaking::Me));
    }

    #[test]
    fn is_unclear_when_two_participants_share_the_name() {
        let mut nodes = window(&[
            "Ava Stone, Computer audio unmuted, Video on, active speaker",
            "Ben Ito, Computer audio unmuted, Video on",
            "Cy Park, Computer audio unmuted, Video off",
        ]);
        nodes.push(node(1, "AXOutline", "", "Participants list"));
        nodes.push(node(2, "AXRow", "", "Ava Stone (Host)"));
        nodes.push(node(2, "AXRow", "", "Ava Stone (Guest)"));
        nodes.push(node(2, "AXRow", "", "Dee Lam (me)"));

        assert_eq!(read(&nodes), Ok(Speaking::Unclear));
    }

    #[test]
    fn names_the_other_person_in_a_two_person_call_once_you_are_known() {
        let mut nodes = window(&[
            "Ava Stone, Computer audio unmuted, Video on",
            "Dee Lam, Computer audio unmuted, Video on",
        ]);
        nodes.push(node(2, "AXRow", "", "Dee Lam (Host, me)"));

        assert_eq!(read(&nodes), Ok(Speaking::Other("Ava Stone".into())));
    }

    #[test]
    fn names_nobody_in_a_two_person_call_while_you_are_unknown() {
        let nodes = window(&[
            "Ava Stone, Computer audio unmuted, Video on",
            "Dee Lam, Computer audio unmuted, Video on",
        ]);

        assert_eq!(read(&nodes), Ok(Speaking::Nobody));
    }

    #[test]
    fn needs_the_meeting_window() {
        let nodes = vec![
            node(0, "AXWindow", "zm.home.window", ""),
            node(1, "AXTabGroup", "", "Ava Stone, Video on, active speaker"),
        ];

        assert_eq!(read(&nodes), Err(Unreadable::NoMeetingWindow));
    }

    #[test]
    fn reads_only_the_meeting_window() {
        let mut nodes = window(&["Ben Ito, Computer audio unmuted, Video on"]);
        nodes.push(node(0, "AXWindow", "zm.chat.window", ""));
        nodes.push(node(
            1,
            "AXGroup",
            "",
            "Ava Stone, Video on, active speaker",
        ));

        assert_eq!(read(&nodes), Ok(Speaking::Nobody));
    }

    #[test]
    fn reports_a_meeting_window_it_cannot_read() {
        let nodes = window(&["Ava Stone, Camera off, speaking now"]);

        assert_eq!(read(&nodes), Err(Unreadable::NoTiles));
    }

    #[test]
    fn splits_participant_tags_from_a_name() {
        assert_eq!(
            split_tags("Dee Lam (Host, me)"),
            ("Dee Lam".to_owned(), vec!["Host", "me"])
        );
        assert_eq!(
            split_tags("Ava (Design)"),
            ("Ava (Design)".to_owned(), Vec::new())
        );
        assert_eq!(split_tags("Ben Ito"), ("Ben Ito".to_owned(), Vec::new()));
    }
}
