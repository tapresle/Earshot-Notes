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
