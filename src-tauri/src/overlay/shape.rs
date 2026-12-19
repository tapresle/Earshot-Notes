use super::placement::{self, Point, Screen, Screens, Size};

pub const WAVEFORM: Size = Size {
    width: 34,
    height: 34,
};
const BUTTON_ROOM: u32 = 40;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Shape {
    pub hovered: bool,
    pub muted: bool,
}

const FULL: Shape = Shape {
    hovered: true,
    muted: true,
};

const REACH: Size = Size {
    width: WAVEFORM.width,
    height: FULL.height(),
};

impl Shape {
    pub const fn height(self) -> u32 {
        WAVEFORM.height + self.room_above() + self.room_below()
    }

    pub fn window_origin(self, anchor: Point) -> Point {
        Point {
            x: anchor.x,
            y: anchor.y - self.room_above() as i32,
        }
    }

    pub fn anchor(self, window_origin: Point) -> Point {
        Point {
            x: window_origin.x,
            y: window_origin.y + self.room_above() as i32,
        }
    }

    const fn room_above(self) -> u32 {
        if self.hovered || self.muted {
            BUTTON_ROOM
        } else {
            0
        }
    }

    const fn room_below(self) -> u32 {
        if self.hovered { BUTTON_ROOM } else { 0 }
    }
}

pub fn place(saved: Option<Point>, margin: u32, screens: &Screens, edges: &[Screen]) -> Point {
    let saved_reach = saved.map(|anchor| FULL.window_origin(anchor));
    let reach = placement::place(saved_reach, REACH, margin, screens);
    snap_to_edge(FULL.anchor(reach), margin, edges)
}

pub fn snap_to_edge(anchor: Point, margin: u32, screens: &[Screen]) -> Point {
    let reach = FULL.window_origin(anchor);
    FULL.anchor(placement::snap_to_edge(reach, REACH, margin, screens))
}

#[cfg(test)]
mod tests;
