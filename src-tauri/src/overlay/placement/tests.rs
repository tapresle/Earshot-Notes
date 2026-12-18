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
