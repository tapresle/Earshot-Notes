use std::collections::{BTreeMap, BTreeSet};

use macos_audio::AxNode;

use super::tile_order::TileOrder;
pub use super::tiles::{Speaking, Unreadable};
use super::tiles::{Tile, speaking, subtree};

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
pub const GALLERY_VIEWS: &[&str] = &["Gallery", "Side-by-side: Gallery"];
pub const TRANSCRIPT: &str = "Closed caption subtitles";

#[derive(Debug, Default)]
pub struct Reader {
    order: TileOrder,
}

impl Reader {
    pub fn read(&mut self, nodes: &[AxNode]) -> Result<Speaking, Unreadable> {
        let window = meeting_window(nodes).ok_or(Unreadable::NoCallWindow)?;
        let mut people = people(window)?;
        let transcript = transcript_speaker(window);
        let last = self
            .order
            .speaker(gallery_view(window), &people.tiles, transcript.as_deref());
        let Some(name) = last else {
            return Ok(people.speaking());
        };
        if transcript.is_some_and(|shown| shown != name) {
            return Ok(Speaking::Nobody);
        }
        for tile in &mut people.tiles {
            tile.active = tile.name == name;
        }
        Ok(people.speaking())
    }
}

struct People {
    tiles: Vec<Tile>,
    me: Option<String>,
    shared: BTreeSet<String>,
}

impl People {
    fn speaking(&self) -> Speaking {
        speaking(&self.tiles, self.me.as_deref(), &self.shared)
    }
}

fn people(window: &[AxNode]) -> Result<People, Unreadable> {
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
    let me = rows
        .iter()
        .find(|(_, is_me)| *is_me)
        .map(|(name, _)| name.clone());
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for (name, _) in &rows {
        *counts.entry(name.as_str()).or_default() += 1;
    }
    let shared: BTreeSet<String> = counts
        .into_iter()
        .filter(|(_, count)| *count > 1)
        .map(|(name, _)| name.to_owned())
        .collect();
    Ok(People { tiles, me, shared })
}

fn gallery_view(window: &[AxNode]) -> Option<&'static str> {
    window.iter().find_map(|node| {
        let (label, view) = node.description.rsplit_once(", ")?;
        if node.role != "AXButton" || !label.starts_with("View ") {
            return None;
        }
        GALLERY_VIEWS.iter().copied().find(|known| *known == view)
    })
}

fn transcript_speaker(window: &[AxNode]) -> Option<String> {
    let table = window
        .iter()
        .position(|node| node.role == "AXTable" && node.description == TRANSCRIPT)?;
    let rows = subtree(window, table);
    let newest = rows.iter().rposition(|node| node.role == "AXRow")?;
    let mut texts = subtree(rows, newest)
        .iter()
        .filter(|node| node.role == "AXStaticText");
    let name = texts.next()?;
    texts.next()?;
    Some(split_tags(&name.value).0)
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
        id: name.clone(),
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

    fn window_with(tiles: &[&str], role: &str, description: &str) -> Vec<AxNode> {
        let mut nodes = window(tiles);
        nodes.push(node(1, role, "", description));
        nodes
    }

    pub fn gallery(tiles: &[&str]) -> Vec<AxNode> {
        window_with(tiles, "AXButton", "View options, Gallery")
    }

    fn with_transcript(mut nodes: Vec<AxNode>, rows: &[&[&str]]) -> Vec<AxNode> {
        nodes.push(node(1, "AXScrollArea", "", ""));
        nodes.push(node(2, "AXTable", "", TRANSCRIPT));
        for row in rows {
            nodes.push(node(3, "AXRow", "", ""));
            if !row.is_empty() {
                nodes.push(node(4, "AXCell", "CellView", ""));
            }
            for text in *row {
                nodes.push(AxNode {
                    value: (*text).into(),
                    ..node(5, "AXStaticText", "", "")
                });
            }
        }
        nodes
    }

    fn read(nodes: &[AxNode]) -> Result<Speaking, Unreadable> {
        Reader::default().read(nodes)
    }

    fn read_after(before: Vec<AxNode>, after: Vec<AxNode>) -> Result<Speaking, Unreadable> {
        let mut reader = Reader::default();
        reader.read(&before)?;
        reader.read(&after)
    }

    pub const AVA: &str = "Ava Stone, Computer audio unmuted, Video off";
    pub const BEN: &str = "Ben Ito , Computer audio unmuted, Video off";
    pub const CY: &str = "Cy Park, Computer audio unmuted, Video off";

    #[test]
    fn names_the_person_whose_tile_moved_to_the_end() {
        let speaking = read_after(gallery(&[AVA, BEN, CY]), gallery(&[AVA, CY, BEN]));

        assert_eq!(speaking, Ok(Speaking::Other("Ben Ito".into())));
    }

    #[test]
    fn prefers_the_active_speaker_mark_to_the_order() {
        let marked = "Ava Stone, Computer audio unmuted, Video off, active speaker";

        let speaking = read_after(gallery(&[AVA, BEN, CY]), gallery(&[marked, CY, BEN]));

        assert_eq!(speaking, Ok(Speaking::Other("Ava Stone".into())));
    }

    #[test]
    fn ignores_the_order_outside_the_gallery_views() {
        for (role, description) in [
            ("AXButton", "View options, Speaker"),
            ("AXButton", "Open Gallery, Gallery"),
            ("AXGroup", "View options, Gallery"),
        ] {
            let speaking = read_after(
                window_with(&[AVA, BEN, CY], role, description),
                window_with(&[AVA, CY, BEN], role, description),
            );

            assert_eq!(speaking, Ok(Speaking::Nobody), "{role} {description}");
        }
    }

    #[test]
    fn uses_the_order_during_a_screen_share() {
        let view = "View options, Side-by-side: Gallery";

        let speaking = read_after(
            window_with(&[AVA, BEN, CY], "AXButton", view),
            window_with(&[AVA, CY, BEN], "AXButton", view),
        );

        assert_eq!(speaking, Ok(Speaking::Other("Ben Ito".into())));
    }

    #[test]
    fn ignores_tables_and_rows_that_show_no_transcript_speaker() {
        let before = gallery(&[AVA, BEN, CY]);
        let after = gallery(&[AVA, CY, BEN]);
        let mut chat = with_transcript(after.clone(), &[&["Ava Stone", "Hi"]]);
        for node in &mut chat {
            if node.role == "AXTable" {
                node.description = "Chat".into();
            }
        }
        let nameless = with_transcript(after, &[&["Hi"]]);

        for nodes in [chat, nameless] {
            assert_eq!(
                read_after(before.clone(), nodes),
                Ok(Speaking::Other("Ben Ito".into()))
            );
        }
    }

    #[test]
    fn ignores_a_muted_tile_that_moved_to_the_end() {
        let muted = "Ben Ito, Computer audio muted, Video off";

        let speaking = read_after(gallery(&[AVA, muted, CY]), gallery(&[AVA, CY, muted]));

        assert_eq!(speaking, Ok(Speaking::Nobody));
    }

    #[test]
    fn reports_you_when_your_tile_moved_to_the_end() {
        let me = "Dee Lam (me), Computer audio unmuted, Video off";

        let speaking = read_after(gallery(&[AVA, me, CY]), gallery(&[AVA, CY, me]));

        assert_eq!(speaking, Ok(Speaking::Me));
    }

    #[test]
    fn needs_the_transcript_to_agree_when_it_is_open() {
        let before = gallery(&[AVA, BEN, CY]);
        let after = gallery(&[AVA, CY, BEN]);
        let shown = |newest: &'static [&'static str]| {
            let rows: &[&[&str]] = &[&[], &["Cy Park", "Hello"], newest];
            read_after(before.clone(), with_transcript(after.clone(), rows))
        };

        assert_eq!(shown(&["Ava Stone", "Hi"]), Ok(Speaking::Nobody));
        assert_eq!(
            shown(&["Ben Ito ", "Hi"]),
            Ok(Speaking::Other("Ben Ito".into()))
        );
    }

    #[test]
    fn names_the_last_tile_at_once_when_the_transcript_shows_the_same_name() {
        let shown = |tiles: &[&str]| {
            read(&with_transcript(
                gallery(tiles),
                &[&["Ben Ito ", "Hello"], &["Ben Ito ", "Hi"]],
            ))
        };

        assert_eq!(
            shown(&[AVA, CY, BEN]),
            Ok(Speaking::Other("Ben Ito".into()))
        );
        assert_eq!(shown(&[AVA, BEN, CY]), Ok(Speaking::Nobody));
    }

    #[test]
    fn ignores_the_transcript_while_its_newest_row_is_off_screen() {
        let rows: &[&[&str]] = &[&["Ava Stone", "Hi"], &[]];

        let speaking = read_after(
            gallery(&[AVA, BEN, CY]),
            with_transcript(gallery(&[AVA, CY, BEN]), rows),
        );

        assert_eq!(speaking, Ok(Speaking::Other("Ben Ito".into())));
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

        assert_eq!(read(&nodes), Err(Unreadable::NoCallWindow));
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
