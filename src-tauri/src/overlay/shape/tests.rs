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

const PLAIN: Controls = Controls {
    hovered: false,
    muted: false,
};
const MUTED: Controls = Controls {
    hovered: false,
    muted: true,
};
const HOVERED: Controls = Controls {
    hovered: true,
    muted: false,
};
const HOVERED_AND_MUTED: Controls = Controls {
    hovered: true,
    muted: true,
};

#[test]
fn the_panel_always_centers_the_waveform() {
    let point = Point { x: 1470, y: 400 };
    assert_eq!(
        PANEL,
        Size {
            width: 34,
            height: 114
        }
    );
    assert_eq!(window_origin(point), Point { x: 1470, y: 360 });
    assert_eq!(anchor(window_origin(point)), point);
}

#[test]
fn entering_a_hidden_slot_does_not_reveal_the_controls_or_take_clicks() {
    for y in [0.0, 33.0, 39.5, 74.0, 79.5, 80.0, 113.5] {
        assert!(!PLAIN.accepts_pointer(y));
    }
    for y in [40.0, 57.0, 73.5] {
        assert!(PLAIN.accepts_pointer(y));
    }
}

#[test]
fn the_visible_muted_microphone_can_start_hover_but_the_stop_slot_cannot() {
    assert!(MUTED.accepts_pointer(80.0));
    assert!(MUTED.accepts_pointer(113.5));
    assert!(MUTED.accepts_pointer(57.0));
    assert!(!MUTED.accepts_pointer(78.0));
    assert!(!MUTED.accepts_pointer(16.0));
}

#[test]
fn hover_survives_crossing_the_gaps_to_both_buttons() {
    for controls in [HOVERED, HOVERED_AND_MUTED] {
        for y in [0.0, 36.5, 57.0, 77.0, 113.5] {
            assert!(controls.accepts_pointer(y));
        }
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
