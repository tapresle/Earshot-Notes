use super::*;

const OVERLAY: Size = Size {
    width: 88,
    height: 192,
};
const MARGIN: u32 = 16;

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
    Rect {
        origin: Point { x, y },
        size: Size { width, height },
    }
}

fn main_screen() -> Rect {
    rect(0, 0, 3024, 1964)
}

fn main_work_area() -> Rect {
    rect(0, 74, 3024, 1890)
}

fn one_screen() -> [Rect; 1] {
    [main_screen()]
}

#[test]
fn places_the_overlay_at_the_right_edge_of_the_main_screen_at_its_middle() {
    let all = one_screen();
    let screens = Screens {
        main_work_area: main_work_area(),
        all: &all,
    };

    let point = place(None, OVERLAY, MARGIN, &screens);

    assert_eq!(
        point,
        Point {
            x: 3024 - 88 - 16,
            y: 74 + (1890 - 192) / 2
        }
    );
}

#[test]
fn keeps_a_saved_position_that_is_on_a_connected_screen() {
    let all = [main_screen(), rect(3024, 0, 2560, 1440)];
    let screens = Screens {
        main_work_area: main_work_area(),
        all: &all,
    };
    let saved = Point { x: 4000, y: 300 };

    assert_eq!(place(Some(saved), OVERLAY, MARGIN, &screens), saved);
}

#[test]
fn keeps_a_saved_position_whose_middle_is_on_a_screen() {
    let all = one_screen();
    let screens = Screens {
        main_work_area: main_work_area(),
        all: &all,
    };
    let saved = Point {
        x: 3024 - 60,
        y: 500,
    };

    assert_eq!(place(Some(saved), OVERLAY, MARGIN, &screens), saved);
}

#[test]
fn goes_back_to_the_default_when_the_saved_screen_is_gone() {
    let all = one_screen();
    let screens = Screens {
        main_work_area: main_work_area(),
        all: &all,
    };
    let on_a_removed_screen = Point { x: 4000, y: 300 };

    let point = place(Some(on_a_removed_screen), OVERLAY, MARGIN, &screens);

    assert_eq!(point, place(None, OVERLAY, MARGIN, &screens));
}

#[test]
fn goes_back_to_the_default_when_the_saved_middle_is_off_every_screen() {
    let all = one_screen();
    let screens = Screens {
        main_work_area: main_work_area(),
        all: &all,
    };
    let mostly_off = Point {
        x: 3024 - 30,
        y: 500,
    };

    let point = place(Some(mostly_off), OVERLAY, MARGIN, &screens);

    assert_eq!(point, place(None, OVERLAY, MARGIN, &screens));
}

#[test]
fn reads_a_saved_position() {
    assert_eq!(parse("120,-40"), Some(Point { x: 120, y: -40 }));
    assert_eq!(
        parse(&format(Point { x: -7, y: 9 })),
        Some(Point { x: -7, y: 9 })
    );
}

#[test]
fn ignores_a_saved_position_it_cannot_read() {
    assert_eq!(parse(""), None);
    assert_eq!(parse("120"), None);
    assert_eq!(parse("a,b"), None);
    assert_eq!(parse("1,2,3"), None);
}

#[test]
fn reads_a_screen_in_its_own_pixels_as_points() {
    let retina = Rect::from_pixels((0, 0), (3024, 1964), 2.0);

    assert_eq!(retina, rect(0, 0, 1512, 982));
}

#[test]
fn reads_a_one_to_one_screen_as_the_same_points() {
    let external = Rect::from_pixels((1512, 0), (2560, 1440), 1.0);

    assert_eq!(external, rect(1512, 0, 2560, 1440));
}

#[test]
fn places_in_points_across_screens_of_different_scales() {
    let all = [
        Rect::from_pixels((0, 0), (3024, 1964), 2.0),
        Rect::from_pixels((1512, 0), (2560, 1440), 1.0),
    ];
    let screens = Screens {
        main_work_area: Rect::from_pixels((0, 74), (3024, 1890), 2.0),
        all: &all,
    };
    let overlay = Size {
        width: 48,
        height: 96,
    };
    let on_the_external_screen = Point { x: 3000, y: 500 };

    assert_eq!(
        place(Some(on_the_external_screen), overlay, 8, &screens),
        on_the_external_screen
    );
    assert_eq!(
        place(None, overlay, 8, &screens),
        Point {
            x: 1512 - 48 - 8,
            y: 37 + (945 - 96) / 2
        }
    );
}

#[test]
fn reads_a_window_position_in_its_own_pixels_as_points() {
    assert_eq!(
        Point::from_pixels(2960, 1000, 2.0),
        Point { x: 1480, y: 500 }
    );
    assert_eq!(
        Point::from_pixels(3000, 500, 1.0),
        Point { x: 3000, y: 500 }
    );
}

const SMALL: Size = Size {
    width: 34,
    height: 34,
};
const EDGE_MARGIN: u32 = 8;

fn main_screen_with_work_area() -> Screen {
    Screen {
        frame: main_screen(),
        work_area: main_work_area(),
    }
}

fn snapped(position: Point) -> Point {
    snap_to_edge(
        position,
        SMALL,
        EDGE_MARGIN,
        &[main_screen_with_work_area()],
    )
}

#[test]
fn snaps_to_the_right_edge_and_keeps_the_height() {
    assert_eq!(
        snapped(Point { x: 2900, y: 900 }),
        Point {
            x: 3024 - 34 - 8,
            y: 900
        }
    );
}

#[test]
fn snaps_to_the_left_edge_and_keeps_the_height() {
    assert_eq!(snapped(Point { x: 120, y: 900 }), Point { x: 8, y: 900 });
}

#[test]
fn snaps_below_the_menu_bar_and_keeps_the_left_side() {
    assert_eq!(
        snapped(Point { x: 1500, y: 150 }),
        Point { x: 1500, y: 74 + 8 }
    );
}

#[test]
fn snaps_above_the_dock_and_keeps_the_left_side() {
    assert_eq!(
        snapped(Point { x: 1500, y: 1850 }),
        Point {
            x: 1500,
            y: 1964 - 34 - 8
        }
    );
}

#[test]
fn moves_an_overlay_dropped_in_the_middle_of_the_screen_to_the_nearest_edge() {
    let middle = Point { x: 1000, y: 1050 };

    let point = snapped(middle);

    assert_eq!(
        point,
        Point {
            x: 1000,
            y: 1964 - 34 - 8
        }
    );
}

#[test]
fn keeps_an_overlay_dropped_in_a_corner_inside_the_margin() {
    assert_eq!(
        snapped(Point {
            x: 3020 - 34,
            y: 76
        }),
        Point {
            x: 3024 - 34 - 8,
            y: 74 + 8
        }
    );
}

#[test]
fn snaps_to_the_edge_of_the_screen_the_overlay_is_on() {
    let external = Screen {
        frame: rect(3024, 0, 2560, 1440),
        work_area: rect(3024, 0, 2560, 1415),
    };
    let screens = [main_screen_with_work_area(), external];

    let point = snap_to_edge(Point { x: 3100, y: 600 }, SMALL, EDGE_MARGIN, &screens);

    assert_eq!(
        point,
        Point {
            x: 3024 + 8,
            y: 600
        }
    );
}

#[test]
fn leaves_an_overlay_whose_middle_is_on_no_screen() {
    let off = Point { x: 5000, y: 600 };

    assert_eq!(snapped(off), off);
}

#[test]
fn snaps_an_overlay_dropped_on_the_menu_bar_to_below_it() {
    assert_eq!(
        snapped(Point { x: 1500, y: 20 }),
        Point { x: 1500, y: 74 + 8 }
    );
}

const EXTRA_HEIGHT: u32 = 40;

#[test]
fn grows_down_when_the_work_area_has_room_below() {
    let anchor = Point { x: 2920, y: 900 };

    let grow = grow_direction(
        anchor,
        OVERLAY,
        EXTRA_HEIGHT,
        &[main_screen_with_work_area()],
    );

    assert_eq!(grow, Grow::Down);
}

#[test]
fn grows_down_when_the_grown_overlay_just_fits_above_the_bottom_of_the_work_area() {
    let anchor = Point {
        x: 2920,
        y: 74 + 1890 - 192 - 40,
    };

    let grow = grow_direction(
        anchor,
        OVERLAY,
        EXTRA_HEIGHT,
        &[main_screen_with_work_area()],
    );

    assert_eq!(grow, Grow::Down);
}

#[test]
fn grows_up_when_the_grown_overlay_would_pass_the_bottom_of_the_work_area() {
    let anchor = Point {
        x: 1400,
        y: 74 + 1890 - 192 - 39,
    };

    let grow = grow_direction(
        anchor,
        OVERLAY,
        EXTRA_HEIGHT,
        &[main_screen_with_work_area()],
    );

    assert_eq!(grow, Grow::Up);
}

#[test]
fn reads_the_bottom_from_the_screen_the_overlay_is_on() {
    let tall = Screen {
        frame: rect(3024, 0, 2560, 2880),
        work_area: rect(3024, 0, 2560, 2880),
    };
    let screens = [main_screen_with_work_area(), tall];
    let lower_than_the_main_screen_ends = Point { x: 4000, y: 2000 };
    let at_the_bottom_of_the_tall_screen = Point {
        x: 4000,
        y: 2880 - 192 - 8,
    };

    assert_eq!(
        grow_direction(
            lower_than_the_main_screen_ends,
            OVERLAY,
            EXTRA_HEIGHT,
            &screens
        ),
        Grow::Down
    );
    assert_eq!(
        grow_direction(
            at_the_bottom_of_the_tall_screen,
            OVERLAY,
            EXTRA_HEIGHT,
            &screens
        ),
        Grow::Up
    );
}

#[test]
fn grows_down_when_the_overlay_is_on_no_screen() {
    let anchor = Point { x: -5000, y: 1900 };

    let grow = grow_direction(
        anchor,
        OVERLAY,
        EXTRA_HEIGHT,
        &[main_screen_with_work_area()],
    );

    assert_eq!(grow, Grow::Down);
}

#[test]
fn keeps_the_window_at_the_anchor_when_it_grows_down() {
    let anchor = Point { x: 100, y: 500 };

    let origin = Grow::Down.window_origin(anchor, EXTRA_HEIGHT);

    assert_eq!(origin, anchor);
    assert_eq!(Grow::Down.anchor(origin, EXTRA_HEIGHT), anchor);
}

#[test]
fn moves_the_window_up_by_the_extra_height_when_it_grows_up() {
    let anchor = Point { x: 100, y: 500 };

    let origin = Grow::Up.window_origin(anchor, EXTRA_HEIGHT);

    assert_eq!(origin, Point { x: 100, y: 460 });
    assert_eq!(Grow::Up.anchor(origin, EXTRA_HEIGHT), anchor);
}
