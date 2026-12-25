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
fn the_panel_has_room_for_two_buttons_above_the_waveform_and_one_below() {
    let point = Point { x: 1470, y: 400 };
    assert_eq!(
        PANEL,
        Size {
            width: 34,
            height: 154
        }
    );
    assert_eq!(window_origin(point), Point { x: 1470, y: 320 });
    assert_eq!(anchor(window_origin(point)), point);
}

#[test]
fn entering_a_hidden_slot_does_not_reveal_the_controls_or_take_clicks() {
    for y in [0.0, 33.0, 39.5, 74.0, 79.5, 80.0, 113.5, 120.0, 153.5] {
        assert!(!PLAIN.accepts_pointer(y));
    }
    for y in [40.0, 57.0, 73.5] {
        assert!(PLAIN.accepts_pointer(y));
    }
}

#[test]
fn the_visible_muted_microphone_can_start_hover_but_the_hidden_buttons_cannot() {
    assert!(MUTED.accepts_pointer(80.0));
    assert!(MUTED.accepts_pointer(113.5));
    assert!(MUTED.accepts_pointer(57.0));
    assert!(!MUTED.accepts_pointer(78.0));
    assert!(!MUTED.accepts_pointer(114.5));
    assert!(!MUTED.accepts_pointer(130.0));
    assert!(!MUTED.accepts_pointer(16.0));
}

#[test]
fn hover_survives_crossing_the_gaps_to_every_button() {
    for controls in [HOVERED, HOVERED_AND_MUTED] {
        for y in [0.0, 36.5, 57.0, 77.0, 113.5, 117.0, 153.5] {
            assert!(controls.accepts_pointer(y));
        }
    }
}

#[test]
fn keeps_room_for_the_mark_and_mute_buttons_below_the_top_of_the_work_area() {
    let dropped = Point { x: 1470, y: 40 };

    let snapped = snap_to_side(dropped, MARGIN, &[screen()]);

    assert_eq!(
        snapped,
        Point {
            x: 1470,
            y: 37 + 88
        }
    );
}

#[test]
fn keeps_room_for_the_stop_button_above_the_bottom_of_the_work_area() {
    let dropped = Point { x: 1470, y: 900 };

    let snapped = snap_to_side(dropped, MARGIN, &[screen()]);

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

    let snapped = snap_to_side(dropped, MARGIN, &[screen()]);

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
        Some(Point { x: 1470, y: 85 }),
        MARGIN,
        &screens,
        &[screen()],
    );

    assert_eq!(
        placed,
        Point {
            x: 1470,
            y: 37 + 88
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

#[test]
fn a_waveform_dropped_at_the_very_top_of_the_screen_still_moves_inside() {
    let snapped = snap_to_side(Point { x: 1470, y: 0 }, MARGIN, &[screen()]);

    assert_eq!(
        snapped,
        Point {
            x: 1470,
            y: 37 + 88
        }
    );
}

#[test]
fn a_waveform_at_the_top_of_a_lower_screen_stays_on_that_screen() {
    let upper = screen();
    let lower = Screen {
        frame: rect(0, 982, 1512, 982),
        work_area: rect(0, 982, 1512, 982),
    };

    let snapped = snap_to_side(Point { x: 1470, y: 985 }, MARGIN, &[upper, lower]);

    assert_eq!(
        snapped,
        Point {
            x: 1470,
            y: 982 + 88
        }
    );
}

#[test]
fn keeps_a_saved_waveform_at_the_top_of_a_lower_screen_on_that_screen() {
    let frames = [rect(0, 982, 1512, 982)];
    let screens = Screens {
        main_work_area: rect(0, 982, 1512, 982),
        all: &frames,
    };
    let lower = Screen {
        frame: frames[0],
        work_area: frames[0],
    };

    let placed = place(Some(Point { x: 8, y: 985 }), MARGIN, &screens, &[lower]);

    assert_eq!(placed, Point { x: 8, y: 982 + 88 });
}

fn placed_from_saved(saved: Point) -> Point {
    let frames = [screen().frame];
    let screens = Screens {
        main_work_area: screen().work_area,
        all: &frames,
    };
    place(Some(saved), MARGIN, &screens, &[screen()])
}

#[test]
fn an_old_saved_position_at_the_top_moves_to_the_nearer_side() {
    let top = 37 + 88;

    assert_eq!(
        placed_from_saved(Point { x: 600, y: top }),
        Point { x: 8, y: top }
    );
    assert_eq!(
        placed_from_saved(Point { x: 900, y: top }),
        Point { x: 1470, y: top }
    );
}

#[test]
fn an_old_saved_position_at_the_bottom_moves_to_the_nearer_side() {
    let bottom = 917 - 48 - 34;

    assert_eq!(
        placed_from_saved(Point { x: 600, y: bottom }),
        Point { x: 8, y: bottom }
    );
    assert_eq!(
        placed_from_saved(Point { x: 900, y: bottom }),
        Point { x: 1470, y: bottom }
    );
}

#[test]
fn a_waveform_dropped_at_the_top_or_bottom_goes_to_a_side_with_the_whole_panel_inside() {
    let snapped = |x, y| snap_to_side(Point { x, y }, MARGIN, &[screen()]);

    assert_eq!(snapped(600, 40), Point { x: 8, y: 37 + 88 });
    assert_eq!(
        snapped(900, 900),
        Point {
            x: 1470,
            y: 917 - 48 - 34
        }
    );
}

#[test]
fn a_dock_at_the_left_moves_the_left_side_and_the_halfway_point() {
    let dock_at_the_left = Screen {
        frame: rect(0, 0, 1512, 982),
        work_area: rect(80, 37, 1432, 945),
    };
    let screens = [dock_at_the_left];
    let snapped = |x| snap_to_side(Point { x, y: 400 }, MARGIN, &screens);
    let halfway = (88 + 1470) / 2;

    assert_eq!(snapped(10), Point { x: 88, y: 400 });
    assert_eq!(snapped(halfway - 1), Point { x: 88, y: 400 });
    assert_eq!(snapped(halfway), Point { x: 1470, y: 400 });
}
