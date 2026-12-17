use super::*;

const GALLERY: Option<&str> = Some("Gallery");
const SHARING: Option<&str> = Some("Side-by-side: Gallery");

fn tiles(names: &[&str]) -> Vec<Tile> {
    names
        .iter()
        .map(|name| Tile {
            id: (*name).into(),
            name: (*name).into(),
            is_me: false,
            muted: false,
            active: false,
        })
        .collect()
}

fn after(reads: &[(Option<&'static str>, &[&str])]) -> Option<String> {
    let mut order = TileOrder::default();
    reads.iter().fold(None, |_, (view, names)| {
        order.speaker(*view, &tiles(names), None)
    })
}

#[test]
fn names_nobody_before_a_tile_moves() {
    let same: &[&str] = &["Ava", "Ben", "Cy"];

    assert_eq!(after(&[(GALLERY, same), (GALLERY, same)]), None);
}

#[test]
fn names_the_person_whose_tile_moved_to_the_end() {
    for view in [GALLERY, SHARING] {
        let speaker = after(&[(view, &["Ava", "Ben", "Cy"]), (view, &["Ava", "Cy", "Ben"])]);

        assert_eq!(speaker.as_deref(), Some("Ben"));
    }
}

#[test]
fn keeps_the_speaker_until_another_tile_moves() {
    let moved: &[(Option<&str>, &[&str])] = &[
        (GALLERY, &["Ava", "Ben", "Cy"]),
        (GALLERY, &["Ava", "Cy", "Ben"]),
        (GALLERY, &["Ava", "Cy", "Ben"]),
    ];
    assert_eq!(after(moved).as_deref(), Some("Ben"));

    let again: Vec<_> = [moved, &[(GALLERY, &["Cy", "Ben", "Ava"])]].concat();
    assert_eq!(after(&again).as_deref(), Some("Ava"));
}

#[test]
fn keeps_the_speaker_when_someone_joins_or_leaves_before_them() {
    let speaker = after(&[
        (GALLERY, &["Ava", "Ben", "Cy"]),
        (GALLERY, &["Ava", "Cy", "Ben"]),
        (GALLERY, &["Ava", "Cy", "Dee", "Ben"]),
        (GALLERY, &["Cy", "Dee", "Ben"]),
    ]);

    assert_eq!(speaker.as_deref(), Some("Ben"));
}

#[test]
fn names_nobody_when_someone_joins_at_the_end() {
    let speaker = after(&[
        (GALLERY, &["Ava", "Ben", "Cy"]),
        (GALLERY, &["Ava", "Cy", "Ben"]),
        (GALLERY, &["Ava", "Cy", "Ben", "Dee"]),
    ]);

    assert_eq!(speaker, None);
}

#[test]
fn names_nobody_when_the_last_person_leaves() {
    let speaker = after(&[
        (GALLERY, &["Ava", "Ben", "Cy", "Dee"]),
        (GALLERY, &["Ava", "Cy", "Dee", "Ben"]),
        (GALLERY, &["Ava", "Cy", "Dee"]),
    ]);

    assert_eq!(speaker, None);
}

#[test]
fn names_nobody_when_a_tile_moves_to_the_front() {
    let speaker = after(&[
        (GALLERY, &["Ava", "Ben", "Cy"]),
        (GALLERY, &["Cy", "Ava", "Ben"]),
    ]);

    assert_eq!(speaker, None);
}

#[test]
fn starts_over_when_the_view_changes() {
    let speaker = after(&[
        (SHARING, &["Ava", "Ben", "Cy"]),
        (SHARING, &["Ava", "Cy", "Ben"]),
        (GALLERY, &["Ava", "Cy", "Ben"]),
    ]);

    assert_eq!(speaker, None);
}

#[test]
fn names_nobody_in_a_view_it_does_not_know() {
    let speaker = after(&[(None, &["Ava", "Ben", "Cy"]), (None, &["Ava", "Cy", "Ben"])]);

    assert_eq!(speaker, None);
}

#[test]
fn needs_more_than_two_tiles() {
    let speaker = after(&[(GALLERY, &["Ava", "Ben"]), (GALLERY, &["Ben", "Ava"])]);

    assert_eq!(speaker, None);
}

#[test]
fn names_nobody_while_two_tiles_share_a_name() {
    let speaker = after(&[
        (GALLERY, &["Ava", "Ava", "Ben", "Cy"]),
        (GALLERY, &["Ava", "Ava", "Cy", "Ben"]),
    ]);

    assert_eq!(speaker, None);
}

#[test]
fn keeps_a_speaker_the_transcript_confirmed_after_it_closes() {
    let mut order = TileOrder::default();
    let shown = tiles(&["Ava", "Ben", "Cy"]);

    let confirmed = order.speaker(GALLERY, &shown, Some("Cy"));

    assert_eq!(confirmed.as_deref(), Some("Cy"));
    assert_eq!(order.speaker(GALLERY, &shown, None).as_deref(), Some("Cy"));
}

#[test]
fn ignores_a_transcript_that_shows_another_name() {
    let shown = tiles(&["Ava", "Ben", "Cy"]);

    assert_eq!(
        TileOrder::default().speaker(GALLERY, &shown, Some("Ava")),
        None
    );
}

#[test]
fn needs_a_known_view_even_when_the_transcript_agrees() {
    let shown = tiles(&["Ava", "Ben", "Cy"]);

    assert_eq!(TileOrder::default().speaker(None, &shown, Some("Cy")), None);
}

#[test]
fn ignores_the_order_once_zoom_marks_a_speaker() {
    let mut order = TileOrder::default();
    let mut marked = tiles(&["Ava", "Ben", "Cy"]);
    marked[0].active = true;
    order.speaker(GALLERY, &marked, None);

    assert_eq!(
        order.speaker(GALLERY, &tiles(&["Ava", "Cy", "Ben"]), Some("Ben")),
        None
    );
}
