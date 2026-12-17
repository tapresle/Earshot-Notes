use std::collections::{BTreeMap, BTreeSet};

use macos_audio::AxNode;

use super::tiles::{Speaking, Tile, Unreadable, speaking, subtree};

pub const BUNDLE_ID: &str = "com.tinyspeck.slackmacgap";
pub const HUDDLE_CLASS: &str = "p-view_contents--huddle";
pub const TILE_CLASS: &str = "p-huddle_peer_tile";
pub const ACTIVE_CLASS: &str = "p-huddle_peer_tile__overlay--active_speaker";
pub const GRID_CLASS: &str = "p-huddle_grid_component";
pub const SHARED_SCREEN_CLASS: &str = "p-huddle_content_active_view__active_screenshare";
pub const SELF_MARK: &str = "-self_";
pub const PROFILE_TEMPLATES: &[(&str, &str)] = &[("View ", "'s profile"), ("View ", "’s profile")];

pub fn read(nodes: &[AxNode]) -> Result<Speaking, Unreadable> {
    let at = nodes
        .iter()
        .position(|node| node.has_class(HUDDLE_CLASS))
        .ok_or(Unreadable::NoCallWindow)?;
    let huddle = subtree(nodes, at);
    let mut tiles = tiles_in(huddle);
    if tiles.is_empty()
        && let Some(grid) = window_of(nodes, at)
            .iter()
            .position(|node| node.has_class(GRID_CLASS))
    {
        tiles = tiles_in(subtree(window_of(nodes, at), grid));
    }
    if tiles.is_empty() {
        return if huddle
            .iter()
            .any(|node| node.has_class(SHARED_SCREEN_CLASS))
        {
            Ok(Speaking::Nobody)
        } else {
            Err(Unreadable::NoTiles)
        };
    }
    let mut ids_by_name: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for tile in &tiles {
        ids_by_name
            .entry(tile.name.as_str())
            .or_default()
            .insert(tile.id.as_str());
    }
    let shared: BTreeSet<String> = ids_by_name
        .into_iter()
        .filter(|(_, ids)| ids.len() > 1)
        .map(|(name, _)| name.to_owned())
        .collect();
    Ok(speaking(&tiles, None, &shared))
}

fn window_of(nodes: &[AxNode], at: usize) -> &[AxNode] {
    let start = nodes[..=at]
        .iter()
        .rposition(|node| node.depth == 0)
        .unwrap_or(0);
    subtree(nodes, start)
}

fn tiles_in(scope: &[AxNode]) -> Vec<Tile> {
    let mut tiles: Vec<Tile> = Vec::new();
    for (at, node) in scope.iter().enumerate() {
        if !node.has_class(TILE_CLASS) {
            continue;
        }
        let name = profile_name(&node.description)
            .or_else(|| profile_name(&node.title))
            .unwrap_or_default();
        let Some(id) =
            user_id(&node.dom_identifier).or_else(|| (!name.is_empty()).then(|| name.clone()))
        else {
            continue;
        };
        let active = subtree(scope, at)
            .iter()
            .any(|inner| inner.has_class(ACTIVE_CLASS));
        match tiles.iter_mut().find(|tile| tile.id == id) {
            Some(seen) => seen.active |= active,
            None => tiles.push(Tile {
                is_me: node.dom_identifier.contains(SELF_MARK),
                muted: false,
                active,
                id,
                name,
            }),
        }
    }
    tiles
}

pub fn user_id(dom_identifier: &str) -> Option<String> {
    dom_identifier
        .split(['_', '-'])
        .rfind(|token| is_user_id(token))
        .map(str::to_owned)
}

pub fn is_user_id(token: &str) -> bool {
    token.len() >= 8
        && token.starts_with(['U', 'W'])
        && token
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
}

pub fn profile_name(text: &str) -> Option<String> {
    let text = text.trim();
    PROFILE_TEMPLATES.iter().find_map(|(prefix, suffix)| {
        let name = text.strip_prefix(prefix)?.strip_suffix(suffix)?.trim();
        (!name.is_empty()).then(|| name.to_owned())
    })
}

#[cfg(test)]
pub(crate) mod tests;
