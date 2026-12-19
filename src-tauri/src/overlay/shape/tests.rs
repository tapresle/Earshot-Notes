use super::*;
use crate::overlay::placement::Rect;

const MARGIN: u32 = 8;

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
    Rect {
        origin: Point { x, y },
        size: Size { width, height },
    }
}

fn screen() -> Screen {
    Screen {
        frame: rect(0, 0, 1512, 982),
        work_area: rect(0, 37, 1512, 880),
    }
}

const PLAIN: Shape = Shape {
    hovered: false,
    muted: false,
};
const MUTED: Shape = Shape {
    hovered: false,
    muted: true,
};
const HOVERED: Shape = Shape {
    hovered: true,
    muted: false,
};
const HOVERED_AND_MUTED: Shape = Shape {
    hovered: true,
    muted: true,
};

#[test]
fn shows_only_the_waveform_when_not_hovered_or_muted() {
    let anchor = Point { x: 1470, y: 400 };

    assert_eq!(PLAIN.height(), 34);
    assert_eq!(PLAIN.window_origin(anchor), anchor);
}

#[test]
fn adds_room_above_the_waveform_for_the_mute_button_while_muted() {
    let anchor = Point { x: 1470, y: 400 };

    assert_eq!(MUTED.height(), 74);
    assert_eq!(MUTED.window_origin(anchor), Point { x: 1470, y: 360 });
}

#[test]
fn adds_room_above_and_below_the_waveform_while_hovered() {
    let anchor = Point { x: 1470, y: 400 };

    for shape in [HOVERED, HOVERED_AND_MUTED] {
        assert_eq!(shape.height(), 114, "{shape:?}");
        assert_eq!(
            shape.window_origin(anchor),
            Point { x: 1470, y: 360 },
            "{shape:?}"
        );
    }
}

#[test]
fn finds_the_waveform_from_the_window_of_each_shape() {
    let anchor = Point { x: 1470, y: 400 };

    for shape in [PLAIN, MUTED, HOVERED, HOVERED_AND_MUTED] {
        assert_eq!(
            shape.anchor(shape.window_origin(anchor)),
            anchor,
            "{shape:?}"
        );
    }
}

#[test]
fn keeps_room_for_the_mute_button_below_the_top_of_the_work_area() {
    let dropped = Point { x: 1470, y: 40 };

    let snapped = snap_to_edge(dropped, MARGIN, &[screen()]);

    assert_eq!(
        snapped,
        Point {
            x: 1470,
            y: 37 + 48
        }
    );
}

#[test]
fn keeps_room_for_the_stop_button_above_the_bottom_of_the_work_area() {
    let dropped = Point { x: 1470, y: 900 };

    let snapped = snap_to_edge(dropped, MARGIN, &[screen()]);

    assert_eq!(
        snapped,
        Point {
            x: 1470,
            y: 917 - 48 - 34
        }
    );
}

#[test]
fn leaves_the_height_of_a_waveform_with_room_on_both_sides() {
    let dropped = Point { x: 1400, y: 400 };

    let snapped = snap_to_edge(dropped, MARGIN, &[screen()]);

    assert_eq!(snapped, Point { x: 1470, y: 400 });
}

#[test]
fn moves_a_saved_position_without_room_for_the_buttons_inside() {
    let frames = [screen().frame];
    let screens = Screens {
        main_work_area: screen().work_area,
        all: &frames,
    };

    let placed = place(
        Some(Point { x: 1470, y: 45 }),
        MARGIN,
        &screens,
        &[screen()],
    );

    assert_eq!(
        placed,
        Point {
            x: 1470,
            y: 37 + 48
        }
    );
}

#[test]
fn keeps_a_saved_position_with_room_for_the_buttons() {
    let frames = [screen().frame];
    let screens = Screens {
        main_work_area: screen().work_area,
        all: &frames,
    };

    let placed = place(
        Some(Point { x: 1470, y: 400 }),
        MARGIN,
        &screens,
        &[screen()],
    );

    assert_eq!(placed, Point { x: 1470, y: 400 });
}

#[test]
fn places_the_waveform_at_the_middle_of_the_right_edge_by_default() {
    let frames = [screen().frame];
    let screens = Screens {
        main_work_area: screen().work_area,
        all: &frames,
    };

    let placed = place(None, MARGIN, &screens, &[screen()]);

    assert_eq!(
        placed,
        Point {
            x: 1512 - 34 - 8,
            y: 37 + (880 - 34) / 2
        }
    );
}
