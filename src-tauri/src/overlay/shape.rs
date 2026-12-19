use super::placement::{self, Point, Screen, Screens, Size};

const WAVEFORM: Size = Size {
    width: 34,
    height: 34,
};
const BUTTON_ROOM: u32 = 40;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Controls {
    pub hovered: bool,
    pub muted: bool,
}

pub const PANEL: Size = Size {
    width: WAVEFORM.width,
    height: WAVEFORM.height + 2 * BUTTON_ROOM,
};

impl Controls {
    pub fn accepts_pointer(self, y_from_bottom: f64) -> bool {
        let wave = f64::from(BUTTON_ROOM)..f64::from(BUTTON_ROOM + WAVEFORM.height);
        self.hovered
            || wave.contains(&y_from_bottom)
            || (self.muted && y_from_bottom >= f64::from(2 * BUTTON_ROOM))
    }
}

pub fn window_origin(anchor: Point) -> Point {
    Point {
        x: anchor.x,
        y: anchor.y - BUTTON_ROOM as i32,
    }
}

pub fn anchor(origin: Point) -> Point {
    Point {
        x: origin.x,
        y: origin.y + BUTTON_ROOM as i32,
    }
}

pub fn place(saved: Option<Point>, margin: u32, screens: &Screens, edges: &[Screen]) -> Point {
    let saved_reach = saved.map(window_origin);
    let reach = placement::place(saved_reach, PANEL, margin, screens);
    snap_to_edge(anchor(reach), margin, edges)
}

pub fn snap_to_edge(point: Point, margin: u32, screens: &[Screen]) -> Point {
    let reach = window_origin(point);
    anchor(placement::snap_to_edge(reach, PANEL, margin, screens))
}

#[cfg(test)]
mod tests;
