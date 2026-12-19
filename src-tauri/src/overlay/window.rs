use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use tauri::{
    App, AppHandle, LogicalPosition, LogicalSize, Manager, Monitor, Size, WebviewUrl, WebviewWindow,
};
use tauri_nspanel::{
    CollectionBehavior, ManagerExt, PanelBuilder, PanelLevel, StyleMask, tauri_panel,
};

use super::placement::{self, Grow, Point, Rect, Screens};
use super::saver::save_when_still;
use super::show_decisions::ShowDecisions;
use super::{LABEL, send_hover};
use crate::store::Store;
use crate::store::settings::RECORDING_OVERLAY_POSITION;

const SIZE: placement::Size = placement::Size {
    width: 34,
    height: 34,
};
const STOP_BUTTON_ROOM: u32 = 40;
const MARGIN: u32 = 8;
const QUIET_AFTER_DRAG: Duration = Duration::from_millis(500);

tauri_panel! {
    panel!(OverlayPanel {
        config: {
            can_become_key_window: false,
            can_become_main_window: false,
            is_floating_panel: true
        }
    })
}

pub struct Overlay {
    placed: Mutex<Option<Point>>,
    grown: Mutex<Option<Grow>>,
    moves: Sender<Point>,
    visible: AtomicBool,
    pub(super) show_decisions: ShowDecisions,
}

pub fn create(app: &App) {
    if let Err(error) = build(app) {
        log::error!("couldn't create the recording overlay: {error}");
    }
}

fn build(app: &App) -> tauri::Result<()> {
    PanelBuilder::<_, OverlayPanel>::new(app.handle(), LABEL)
        .url(WebviewUrl::App("overlay.html".into()))
        .title("Earshot Notes recording")
        .size(Size::Logical(LogicalSize::new(
            SIZE.width.into(),
            SIZE.height.into(),
        )))
        .level(PanelLevel::Status)
        .floating(true)
        .hides_on_deactivate(false)
        .has_shadow(false)
        .transparent(true)
        .collection_behavior(
            CollectionBehavior::new()
                .can_join_all_spaces()
                .full_screen_auxiliary()
                .stationary(),
        )
        .add_style_mask(StyleMask::empty().nonactivating_panel())
        .with_window(|window| {
            window
                .visible(false)
                .focused(false)
                .decorations(false)
                .transparent(true)
                .shadow(false)
                .resizable(false)
                .skip_taskbar(true)
                .always_on_top(true)
                .accept_first_mouse(true)
                .content_protected(true)
        })
        .build()?;
    let store = app.state::<Arc<Store>>().inner().clone();
    let handle = app.handle().clone();
    let (moves, positions) = channel();
    thread::Builder::new()
        .name("overlay-position".into())
        .spawn(move || {
            save_when_still(
                positions,
                QUIET_AFTER_DRAG,
                macos_audio::mouse_button_down,
                |dropped| save(&store, snap_on_main_thread(&handle, dropped)),
            )
        })?;
    app.manage(Overlay {
        placed: Mutex::new(None),
        grown: Mutex::new(None),
        moves,
        visible: AtomicBool::new(false),
        show_decisions: ShowDecisions::default(),
    });
    track_hover(app.handle())
}

fn track_hover(app: &AppHandle) -> tauri::Result<()> {
    let Some(window) = app.get_webview_window(LABEL) else {
        return Ok(());
    };
    let handle = app.clone();
    let started = macos_audio::track_hover(window.ns_window()?, move |inside| {
        hover_changed(&handle, inside)
    });
    if !started {
        log::error!("couldn't watch the mouse over the recording overlay");
    }
    Ok(())
}

fn hover_changed(app: &AppHandle, inside: bool) {
    let (Some(overlay), Some(window)) = (app.try_state::<Overlay>(), app.get_webview_window(LABEL))
    else {
        return;
    };
    let resized = if inside {
        overlay.grow(&window)
    } else {
        overlay.shrink(&window)
    };
    if let Err(error) = resized {
        log::warn!("couldn't show or hide the stop button on the recording overlay: {error}");
    }
}

fn snap_on_main_thread(app: &AppHandle, dropped: Point) -> Point {
    let (sender, snapped) = channel();
    let handle = app.clone();
    let queued = app.run_on_main_thread(move || {
        let _ = sender.send(snap(&handle, dropped));
    });
    if let Err(error) = queued {
        log::error!("couldn't move the recording overlay to an edge: {error}");
        return dropped;
    }
    snapped.recv().unwrap_or(dropped)
}

fn snap(app: &AppHandle, dropped: Point) -> Point {
    let (Some(overlay), Some(window)) = (app.try_state::<Overlay>(), app.get_webview_window(LABEL))
    else {
        return dropped;
    };
    let screens = match screens_with_work_areas(&window) {
        Ok(screens) => screens,
        Err(error) => {
            log::warn!(
                "couldn't read the screens to move the recording overlay to an edge: {error}"
            );
            return dropped;
        }
    };
    let snapped = placement::snap_to_edge(dropped, SIZE, MARGIN, &screens);
    let anchor = if snapped == dropped {
        dropped
    } else {
        let before = overlay.placed().replace(snapped);
        if let Err(error) = set_origin(&window, overlay.window_origin(snapped)) {
            log::error!("couldn't move the recording overlay to an edge: {error}");
            *overlay.placed() = before;
            return dropped;
        }
        snapped
    };
    overlay.settle(&window, anchor, &screens);
    anchor
}

fn save(store: &Store, position: Point) {
    let text = placement::format(position);
    if let Err(error) = store.set_setting(RECORDING_OVERLAY_POSITION, Some(&text)) {
        log::error!("couldn't save where the recording overlay is: {error}");
    }
}

pub fn moved(window: &tauri::Window) {
    let (Some(overlay), Some(webview)) = (
        window.try_state::<Overlay>(),
        window.get_webview_window(LABEL),
    ) else {
        return;
    };
    let origin = match origin(&webview) {
        Ok(origin) => origin,
        Err(error) => {
            log::warn!("couldn't read where the recording overlay moved: {error}");
            return;
        }
    };
    let anchor = overlay.anchor(origin);
    if *overlay.placed() == Some(anchor) {
        return;
    }
    if overlay.moves.send(anchor).is_err() {
        log::error!("couldn't save where the recording overlay is: the saver stopped");
    }
}

impl Overlay {
    pub fn is_visible(&self) -> bool {
        self.visible.load(Ordering::Relaxed)
    }

    fn placed(&self) -> MutexGuard<'_, Option<Point>> {
        self.placed.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn grown(&self) -> MutexGuard<'_, Option<Grow>> {
        self.grown.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn anchor(&self, window_origin: Point) -> Point {
        match *self.grown() {
            Some(grow) => grow.anchor(window_origin, STOP_BUTTON_ROOM),
            None => window_origin,
        }
    }

    fn window_origin(&self, anchor: Point) -> Point {
        match *self.grown() {
            Some(grow) => grow.window_origin(anchor, STOP_BUTTON_ROOM),
            None => anchor,
        }
    }

    fn grow(&self, window: &WebviewWindow) -> tauri::Result<()> {
        if self.grown().is_some() {
            return Ok(());
        }
        let anchor = origin(window)?;
        let screens = screens_with_work_areas(window)?;
        let grow = placement::grow_direction(anchor, SIZE, STOP_BUTTON_ROOM, &screens);
        *self.placed() = Some(anchor);
        *self.grown() = Some(grow);
        send_hover(window.app_handle(), grow, true);
        let height = SIZE.height + STOP_BUTTON_ROOM;
        if let Err(error) = resize(window, height, grow.window_origin(anchor, STOP_BUTTON_ROOM)) {
            *self.grown() = None;
            send_hover(window.app_handle(), grow, false);
            if let Err(restore) = resize(window, SIZE.height, anchor) {
                log::warn!("couldn't put the recording overlay back: {restore}");
            }
            return Err(error);
        }
        Ok(())
    }

    fn shrink(&self, window: &WebviewWindow) -> tauri::Result<()> {
        let Some(grow) = self.grown().take() else {
            return Ok(());
        };
        send_hover(window.app_handle(), grow, false);
        let anchor = origin(window)
            .map(|origin| grow.anchor(origin, STOP_BUTTON_ROOM))
            .or_else(|error| self.placed().ok_or(error))?;
        *self.placed() = Some(anchor);
        resize(window, SIZE.height, anchor)
    }

    fn settle(&self, window: &WebviewWindow, anchor: Point, screens: &[placement::Screen]) {
        if self.grown().is_some() {
            if let Err(error) = self.shrink(window).and_then(|()| self.grow(window)) {
                log::warn!("couldn't move the stop button on the recording overlay: {error}");
            }
            return;
        }
        let grow = placement::grow_direction(anchor, SIZE, STOP_BUTTON_ROOM, screens);
        send_hover(window.app_handle(), grow, false);
    }

    pub(super) fn place(&self, app: &AppHandle, store: &Store) {
        let Some(window) = app.get_webview_window(LABEL) else {
            log::error!("the recording overlay window is missing");
            return;
        };
        if let Err(error) = self.move_into_place(&window, store) {
            log::error!("couldn't place the recording overlay: {error}");
        }
    }

    fn move_into_place(&self, window: &WebviewWindow, store: &Store) -> tauri::Result<()> {
        let Some(main) = window.primary_monitor()? else {
            log::warn!("couldn't find the main screen; the recording overlay stays where it was");
            return Ok(());
        };
        let all: Vec<Rect> = window.available_monitors()?.iter().map(screen).collect();
        let screens = Screens {
            main_work_area: work_area(&main),
            all: &all,
        };
        let saved = store
            .setting(RECORDING_OVERLAY_POSITION)
            .unwrap_or_else(|error| {
                log::error!("couldn't read where the recording overlay was: {error}");
                None
            })
            .as_deref()
            .and_then(placement::parse);
        let point = placement::place(saved, SIZE, MARGIN, &screens);
        *self.placed() = Some(point);
        set_origin(window, self.window_origin(point))?;
        let grow = placement::grow_direction(
            point,
            SIZE,
            STOP_BUTTON_ROOM,
            &screens_with_work_areas(window)?,
        );
        send_hover(window.app_handle(), grow, false);
        Ok(())
    }

    pub(super) fn show_on_main_thread(&self, app: &AppHandle, show: bool) {
        if !show
            && let Some(window) = app.get_webview_window(LABEL)
            && let Err(error) = self.shrink(&window)
        {
            log::warn!("couldn't hide the stop button on the recording overlay: {error}");
        }
        match app.get_webview_panel(LABEL) {
            Ok(panel) if show => panel.show(),
            Ok(panel) => panel.hide(),
            Err(error) => {
                log::error!("the recording overlay panel is missing: {error:?}");
                return;
            }
        }
        self.visible.store(show, Ordering::Relaxed);
    }
}

fn origin(window: &WebviewWindow) -> tauri::Result<Point> {
    let pixels = window.outer_position()?;
    Ok(Point::from_pixels(
        pixels.x,
        pixels.y,
        window.scale_factor()?,
    ))
}

fn set_origin(window: &WebviewWindow, origin: Point) -> tauri::Result<()> {
    window.set_position(LogicalPosition::new(origin.x, origin.y))
}

fn resize(window: &WebviewWindow, height: u32, origin: Point) -> tauri::Result<()> {
    set_height(window, height)?;
    set_origin(window, origin)
}

fn set_height(window: &WebviewWindow, height: u32) -> tauri::Result<()> {
    window.set_size(Size::Logical(LogicalSize::new(
        SIZE.width.into(),
        height.into(),
    )))
}

fn screens_with_work_areas(window: &WebviewWindow) -> tauri::Result<Vec<placement::Screen>> {
    Ok(window
        .available_monitors()?
        .iter()
        .map(|monitor| placement::Screen {
            frame: screen(monitor),
            work_area: work_area(monitor),
        })
        .collect())
}

fn screen(monitor: &Monitor) -> Rect {
    let (position, size) = (monitor.position(), monitor.size());
    Rect::from_pixels(
        (position.x, position.y),
        (size.width, size.height),
        monitor.scale_factor(),
    )
}

fn work_area(monitor: &Monitor) -> Rect {
    let area = monitor.work_area();
    Rect::from_pixels(
        (area.position.x, area.position.y),
        (area.size.width, area.size.height),
        monitor.scale_factor(),
    )
}
