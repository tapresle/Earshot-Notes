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
pub(crate) mod tests;
