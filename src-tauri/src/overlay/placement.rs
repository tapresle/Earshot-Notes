#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

pub struct Screens<'a> {
    pub main_work_area: Rect,
    pub all: &'a [Rect],
}

pub fn place(saved: Option<Point>, overlay: Size, margin: u32, screens: &Screens) -> Point {
    saved
        .filter(|&position| is_on_a_screen(position, overlay, screens.all))
        .unwrap_or_else(|| right_edge_middle(screens.main_work_area, overlay, margin))
}

pub struct Screen {
    pub frame: Rect,
    pub work_area: Rect,
}

pub fn snap_to_edge(position: Point, overlay: Size, margin: u32, screens: &[Screen]) -> Point {
    let Some(screen) = screens
        .iter()
        .find(|screen| screen.frame.contains(middle(position, overlay)))
    else {
        return position;
    };
    let inside = Inside::new(screen.work_area, overlay, margin);
    let x = position.x.clamp(inside.left, inside.right);
    let y = position.y.clamp(inside.top, inside.bottom);
    let gaps = [
        (x - inside.left, Point { x: inside.left, y }),
        (inside.right - x, Point { x: inside.right, y }),
        (y - inside.top, Point { x, y: inside.top }),
        (
            inside.bottom - y,
            Point {
                x,
                y: inside.bottom,
            },
        ),
    ];
    gaps.into_iter()
        .min_by_key(|&(gap, _)| gap)
        .map_or(position, |(_, point)| point)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grow {
    Down,
    Up,
}

pub fn grow_direction(anchor: Point, overlay: Size, extra_height: u32, screens: &[Screen]) -> Grow {
    let Some(screen) = screens
        .iter()
        .find(|screen| screen.frame.contains(middle(anchor, overlay)))
    else {
        return Grow::Down;
    };
    let grown_bottom = anchor.y + overlay.height as i32 + extra_height as i32;
    if grown_bottom <= screen.work_area.bottom() {
        Grow::Down
    } else {
        Grow::Up
    }
}

impl Grow {
    pub fn window_origin(self, anchor: Point, extra_height: u32) -> Point {
        match self {
            Grow::Down => anchor,
            Grow::Up => Point {
                x: anchor.x,
                y: anchor.y - extra_height as i32,
            },
        }
    }

    pub fn anchor(self, window_origin: Point, extra_height: u32) -> Point {
        match self {
            Grow::Down => window_origin,
            Grow::Up => Point {
                x: window_origin.x,
                y: window_origin.y + extra_height as i32,
            },
        }
    }
}

struct Inside {
    left: i32,
    right: i32,
    top: i32,
    bottom: i32,
}

impl Inside {
    fn new(area: Rect, overlay: Size, margin: u32) -> Self {
        let margin = margin as i32;
        let left = area.origin.x + margin;
        let top = area.origin.y + margin;
        Inside {
            left,
            right: (area.origin.x + area.size.width as i32 - overlay.width as i32 - margin)
                .max(left),
            top,
            bottom: (area.origin.y + area.size.height as i32 - overlay.height as i32 - margin)
                .max(top),
        }
    }
}

fn right_edge_middle(work_area: Rect, overlay: Size, margin: u32) -> Point {
    let right = work_area.origin.x + work_area.size.width as i32;
    let free_height = work_area.size.height as i32 - overlay.height as i32;
    Point {
        x: right - overlay.width as i32 - margin as i32,
        y: work_area.origin.y + free_height / 2,
    }
}

fn is_on_a_screen(position: Point, overlay: Size, screens: &[Rect]) -> bool {
    let middle = middle(position, overlay);
    screens.iter().any(|screen| screen.contains(middle))
}

fn middle(position: Point, overlay: Size) -> Point {
    Point {
        x: position.x + overlay.width as i32 / 2,
        y: position.y + overlay.height as i32 / 2,
    }
}

impl Point {
    pub fn from_pixels(x: i32, y: i32, scale: f64) -> Self {
        Point {
            x: (f64::from(x) / scale).round() as i32,
            y: (f64::from(y) / scale).round() as i32,
        }
    }
}

impl Rect {
    pub fn from_pixels(origin: (i32, i32), size: (u32, u32), scale: f64) -> Self {
        let points = |pixels: u32| (f64::from(pixels) / scale).round() as u32;
        Rect {
            origin: Point::from_pixels(origin.0, origin.1, scale),
            size: Size {
                width: points(size.0),
                height: points(size.1),
            },
        }
    }

    fn contains(&self, point: Point) -> bool {
        let right = self.origin.x + self.size.width as i32;
        (self.origin.x..right).contains(&point.x)
            && (self.origin.y..self.bottom()).contains(&point.y)
    }

    fn bottom(&self) -> i32 {
        self.origin.y + self.size.height as i32
    }
}

pub fn parse(saved: &str) -> Option<Point> {
    let (x, y) = saved.split_once(',')?;
    Some(Point {
        x: x.parse().ok()?,
        y: y.parse().ok()?,
    })
}

pub fn format(point: Point) -> String {
    format!("{},{}", point.x, point.y)
}

#[cfg(test)]
mod tests;
