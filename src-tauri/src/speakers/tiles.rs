use std::collections::{BTreeMap, BTreeSet};

use macos_audio::AxNode;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Speaking {
    Other(String),
    Me,
    Nobody,
    Unclear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Unreadable {
    NoCallWindow,
    NoTiles,
}

impl Unreadable {
    pub fn reason(self) -> &'static str {
        match self {
            Unreadable::NoCallWindow => "no call window",
            Unreadable::NoTiles => "no participant tiles in the call window",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tile {
    pub id: String,
    pub name: String,
    pub is_me: bool,
    pub muted: bool,
    pub active: bool,
}

pub fn speaking(tiles: &[Tile], me: Option<&str>, shared: &BTreeSet<String>) -> Speaking {
    let me = tiles
        .iter()
        .find(|tile| tile.is_me)
        .map(|tile| tile.id.as_str())
        .or(me);
    let named = |tile: &Tile| {
        if Some(tile.id.as_str()) == me {
            Speaking::Me
        } else if tile.name.is_empty() || shared.contains(&tile.name) {
            Speaking::Unclear
        } else {
            Speaking::Other(tile.name.clone())
        }
    };
    let everyone: BTreeMap<&str, &Tile> = tiles.iter().map(|t| (t.id.as_str(), t)).collect();
    let active: BTreeMap<&str, &Tile> = tiles
        .iter()
        .filter(|tile| tile.active && !tile.muted)
        .map(|tile| (tile.id.as_str(), tile))
        .collect();
    match active.len() {
        0 => match (me, everyone.len()) {
            (Some(me), 2) if everyone.contains_key(me) => everyone
                .values()
                .find(|tile| tile.id != me)
                .map_or(Speaking::Nobody, |tile| named(tile)),
            _ => Speaking::Nobody,
        },
        1 => active
            .values()
            .next()
            .map_or(Speaking::Nobody, |tile| named(tile)),
        _ => Speaking::Unclear,
    }
}

pub fn subtree(nodes: &[AxNode], start: usize) -> &[AxNode] {
    let depth = nodes[start].depth;
    let end = nodes[start + 1..]
        .iter()
        .position(|node| node.depth <= depth)
        .map_or(nodes.len(), |offset| start + 1 + offset);
    &nodes[start..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tile(id: &str, name: &str, active: bool) -> Tile {
        Tile {
            id: id.into(),
            name: name.into(),
            is_me: false,
            muted: false,
            active,
        }
    }

    #[test]
    fn names_nobody_for_a_tile_without_a_name() {
        let tiles = [tile("U1", "", true), tile("U2", "Ben Ito", false)];

        assert_eq!(speaking(&tiles, None, &BTreeSet::new()), Speaking::Unclear);
    }

    #[test]
    fn tells_apart_two_people_with_different_ids() {
        let tiles = [tile("U1", "Ava Stone", true), tile("U2", "Ava Stone", true)];

        assert_eq!(speaking(&tiles, None, &BTreeSet::new()), Speaking::Unclear);
    }

    #[test]
    fn takes_subtrees_by_depth() {
        let node = |depth| AxNode {
            depth,
            ..AxNode::default()
        };
        let nodes = [node(0), node(1), node(2), node(1), node(0)];

        assert_eq!(subtree(&nodes, 1).len(), 2);
        assert_eq!(subtree(&nodes, 3).len(), 1);
        assert_eq!(subtree(&nodes, 0).len(), 4);
    }
}
