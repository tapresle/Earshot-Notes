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
pub(crate) mod tests {
    use super::*;

    pub fn el(depth: usize, role: &str, id: &str, classes: &str, description: &str) -> AxNode {
        AxNode {
            depth,
            role: role.into(),
            dom_identifier: id.into(),
            dom_classes: classes.split_whitespace().map(str::to_owned).collect(),
            description: description.into(),
            ..AxNode::default()
        }
    }

    pub struct Person {
        pub id: &'static str,
        pub name: &'static str,
        pub speaking: bool,
    }

    pub fn person(id: &'static str, name: &'static str, speaking: bool) -> Person {
        Person { id, name, speaking }
    }

    fn tile_nodes(depth: usize, person: &Person) -> Vec<AxNode> {
        let overlay = if person.speaking {
            "p-huddle_peer_tile__mic_overlay p-huddle_peer_tile__overlay--active_speaker"
        } else {
            "p-huddle_peer_tile__mic_overlay"
        };
        vec![
            el(
                depth,
                "AXCell",
                &format!("huddle-grid-gridcell-{}", person.id),
                TILE_CLASS,
                &format!("View {}'s profile", person.name),
            ),
            el(depth + 1, "AXGroup", "", overlay, ""),
        ]
    }

    pub fn huddle(people: &[Person]) -> Vec<AxNode> {
        let mut nodes = vec![
            el(0, "AXWindow", "", "", ""),
            el(
                1,
                "AXGroup",
                "",
                "p-view_contents p-view_contents--huddle",
                "",
            ),
            el(2, "AXTable", "", GRID_CLASS, ""),
            el(3, "AXRow", "", "", ""),
        ];
        for person in people {
            nodes.extend(tile_nodes(4, person));
        }
        nodes.push(el(3, "AXColumn", "", "", ""));
        for person in people {
            nodes.extend(tile_nodes(4, person));
        }
        nodes.push(el(2, "AXButton", "", "", "Leave Huddle"));
        nodes
    }

    #[test]
    fn names_the_one_person_speaking() {
        let nodes = huddle(&[
            person("self_U01AAAAAAA", "Dee Lam", false),
            person("U02BBBBBBB", "Ava Stone", true),
            person("U03CCCCCCC", "Ben Ito", false),
        ]);

        assert_eq!(read(&nodes), Ok(Speaking::Other("Ava Stone".into())));
    }

    #[test]
    fn reports_you_from_your_own_tile() {
        let nodes = huddle(&[
            person("self_U01AAAAAAA", "Dee Lam", true),
            person("U02BBBBBBB", "Ava Stone", false),
            person("U03CCCCCCC", "Ben Ito", false),
        ]);

        assert_eq!(read(&nodes), Ok(Speaking::Me));
    }

    #[test]
    fn names_the_other_person_in_a_two_person_huddle() {
        let nodes = huddle(&[
            person("self_U01AAAAAAA", "Dee Lam", false),
            person("U02BBBBBBB", "Ava Stone", false),
        ]);

        assert_eq!(read(&nodes), Ok(Speaking::Other("Ava Stone".into())));
    }

    #[test]
    fn names_nobody_in_a_huddle_with_only_you() {
        let nodes = huddle(&[person("self_U01AAAAAAA", "Dee Lam", false)]);

        assert_eq!(read(&nodes), Ok(Speaking::Nobody));
    }

    #[test]
    fn is_unclear_when_two_people_speak() {
        let nodes = huddle(&[
            person("self_U01AAAAAAA", "Dee Lam", false),
            person("U02BBBBBBB", "Ava Stone", true),
            person("U03CCCCCCC", "Ben Ito", true),
        ]);

        assert_eq!(read(&nodes), Ok(Speaking::Unclear));
    }

    #[test]
    fn is_unclear_when_two_people_share_a_name() {
        let nodes = huddle(&[
            person("self_U01AAAAAAA", "Dee Lam", false),
            person("U02BBBBBBB", "Ava Stone", true),
            person("U03CCCCCCC", "Ava Stone", false),
        ]);

        assert_eq!(read(&nodes), Ok(Speaking::Unclear));
    }

    #[test]
    fn reads_tiles_from_a_grid_outside_the_huddle_area() {
        let nodes = vec![
            el(0, "AXWindow", "", "", ""),
            el(1, "AXGroup", "", HUDDLE_CLASS, ""),
            el(1, "AXTable", "", GRID_CLASS, ""),
            el(
                2,
                "AXCell",
                "huddle-grid-gridcell-self_U01AAAAAAA",
                TILE_CLASS,
                "View Dee Lam's profile",
            ),
            el(
                2,
                "AXCell",
                "huddle-grid-gridcell-U02BBBBBBB",
                TILE_CLASS,
                "View Ava Stone’s profile",
            ),
            el(3, "AXGroup", "", ACTIVE_CLASS, ""),
            el(
                2,
                "AXCell",
                "huddle-grid-gridcell-U03CCCCCCC",
                TILE_CLASS,
                "View Ben Ito's profile",
            ),
        ];

        assert_eq!(read(&nodes), Ok(Speaking::Other("Ava Stone".into())));
    }

    #[test]
    fn takes_the_speaker_mark_from_either_copy_of_a_tile() {
        let mut nodes = huddle(&[
            person("self_U01AAAAAAA", "Dee Lam", false),
            person("U02BBBBBBB", "Ava Stone", true),
            person("U03CCCCCCC", "Ben Ito", false),
        ]);
        let first_mark = nodes
            .iter()
            .position(|node| node.has_class(ACTIVE_CLASS))
            .unwrap();
        nodes[first_mark]
            .dom_classes
            .retain(|class| class != ACTIVE_CLASS);

        assert_eq!(read(&nodes), Ok(Speaking::Other("Ava Stone".into())));
    }

    #[test]
    fn names_nobody_while_a_shared_screen_hides_the_tiles() {
        let nodes = vec![
            el(0, "AXWindow", "", "", ""),
            el(1, "AXGroup", "", HUDDLE_CLASS, ""),
            el(2, "AXGroup", "", SHARED_SCREEN_CLASS, ""),
        ];

        assert_eq!(read(&nodes), Ok(Speaking::Nobody));
    }

    #[test]
    fn reports_a_huddle_area_it_cannot_read() {
        let nodes = vec![
            el(0, "AXWindow", "", "", ""),
            el(1, "AXGroup", "", HUDDLE_CLASS, ""),
            el(2, "AXCell", "", "p-huddle_member_card", "Ava Stone"),
        ];

        assert_eq!(read(&nodes), Err(Unreadable::NoTiles));
    }

    #[test]
    fn needs_the_huddle_area() {
        let nodes = vec![el(0, "AXWindow", "", "p-client", "")];

        assert_eq!(read(&nodes), Err(Unreadable::NoCallWindow));
    }

    #[test]
    fn reads_only_the_huddle_window_for_a_grid() {
        let nodes = vec![
            el(0, "AXWindow", "", "", ""),
            el(1, "AXTable", "", GRID_CLASS, ""),
            el(
                2,
                "AXCell",
                "huddle-grid-gridcell-U02BBBBBBB",
                TILE_CLASS,
                "View Ava Stone's profile",
            ),
            el(3, "AXGroup", "", ACTIVE_CLASS, ""),
            el(0, "AXWindow", "", "", ""),
            el(1, "AXGroup", "", HUDDLE_CLASS, ""),
        ];

        assert_eq!(read(&nodes), Err(Unreadable::NoTiles));
    }

    #[test]
    fn reads_user_ids_and_profile_names() {
        assert_eq!(
            user_id("huddle-grid-gridcell-self_U01ABCDE2FG").as_deref(),
            Some("U01ABCDE2FG")
        );
        assert_eq!(user_id("huddle-grid-gridcell").as_deref(), None);
        assert_eq!(user_id("channel-C0123ABCDE").as_deref(), None);
        assert_eq!(
            profile_name("View Ava Stone's profile").as_deref(),
            Some("Ava Stone")
        );
        assert_eq!(
            profile_name("View Ava Stone’s profile").as_deref(),
            Some("Ava Stone")
        );
        assert_eq!(profile_name("View 's profile"), None);
        assert_eq!(profile_name("Ava Stone"), None);
    }
}
