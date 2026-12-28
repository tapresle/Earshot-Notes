use tauri::{LogicalPosition, Monitor, WebviewWindow};

use super::placement::{self, Point, Rect};

pub(super) fn origin(window: &WebviewWindow) -> tauri::Result<Point> {
    let pixels = window.outer_position()?;
    Ok(Point::from_pixels(
        pixels.x,
        pixels.y,
        window.scale_factor()?,
    ))
}

pub(super) fn set_origin(window: &WebviewWindow, origin: Point) -> tauri::Result<()> {
    window.set_position(LogicalPosition::new(origin.x, origin.y))
}

pub(super) fn screens_with_work_areas(
    window: &WebviewWindow,
) -> tauri::Result<Vec<placement::Screen>> {
    Ok(with_work_areas(&window.available_monitors()?))
}

pub(super) fn with_work_areas(monitors: &[Monitor]) -> Vec<placement::Screen> {
    monitors
        .iter()
        .map(|monitor| placement::Screen {
            frame: screen(monitor),
            work_area: work_area(monitor),
        })
        .collect()
}

pub(super) fn screen(monitor: &Monitor) -> Rect {
    let (position, size) = (monitor.position(), monitor.size());
    Rect::from_pixels(
        (position.x, position.y),
        (size.width, size.height),
        monitor.scale_factor(),
    )
}

pub(super) fn work_area(monitor: &Monitor) -> Rect {
    let area = monitor.work_area();
    Rect::from_pixels(
        (area.position.x, area.position.y),
        (area.size.width, area.size.height),
        monitor.scale_factor(),
    )
}
