use super::placement::{self, Point, Screen, Screens, Size};

const WAVEFORM: Size = Size {
    width: 34,
    height: 34,
};
const BUTTON_ROOM: u32 = 40;
const ROOM_ABOVE: u32 = 2 * BUTTON_ROOM;
const ROOM_BELOW: u32 = BUTTON_ROOM;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Controls {
    pub hovered: bool,
    pub muted: bool,
}

pub const PANEL: Size = Size {
    width: WAVEFORM.width,
    height: ROOM_ABOVE + WAVEFORM.height + ROOM_BELOW,
};

impl Controls {
    pub fn accepts_pointer(self, y_from_bottom: f64) -> bool {
        let row = |bottom: u32| f64::from(bottom)..f64::from(bottom + WAVEFORM.height);
        let wave = row(ROOM_BELOW);
        let mute = row(ROOM_BELOW + BUTTON_ROOM);
        self.hovered
            || wave.contains(&y_from_bottom)
            || (self.muted && mute.contains(&y_from_bottom))
    }
}

pub fn window_origin(anchor: Point) -> Point {
    Point {
        x: anchor.x,
        y: anchor.y - ROOM_ABOVE as i32,
    }
}

pub fn anchor(origin: Point) -> Point {
    Point {
        x: origin.x,
        y: origin.y + ROOM_ABOVE as i32,
    }
}

pub fn place(saved: Option<Point>, margin: u32, screens: &Screens, work_areas: &[Screen]) -> Point {
    snap_to_side(
        placement::place(saved, WAVEFORM, margin, screens),
        margin,
        work_areas,
    )
}

pub fn snap_to_side(point: Point, margin: u32, screens: &[Screen]) -> Point {
    placement::screen_under(point, WAVEFORM, screens).map_or(point, |screen| {
        anchor(placement::move_to_side(
            window_origin(point),
            PANEL,
            margin,
            screen.work_area,
        ))
    })
}

#[cfg(test)]
mod tests;
