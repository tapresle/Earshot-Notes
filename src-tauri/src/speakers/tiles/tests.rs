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
