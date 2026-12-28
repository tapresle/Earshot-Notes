use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use tauri::{AppHandle, Manager, WebviewWindow};
use tauri_nspanel::ManagerExt;

use super::panel::build_panel;
use super::placement::{self, Point, Rect, Screens};
use super::saver::save_when_still;
use super::screens::{
    origin, screen, screens_with_work_areas, set_origin, with_work_areas, work_area,
};
use super::shape::{self, Controls};
use super::show_decisions::ShowDecisions;
use super::{LABEL, send_hover};
use crate::store::Store;
use crate::store::settings::RECORDING_OVERLAY_POSITION;

const MARGIN: u32 = 8;
const QUIET_AFTER_DRAG: Duration = Duration::from_millis(500);

pub struct Overlay {
    placed: Mutex<Option<Point>>,
    controls: Mutex<Controls>,
    moves: Sender<Point>,
    visible: AtomicBool,
    pub(super) show_decisions: ShowDecisions,
}

pub fn create(app: &AppHandle) {
    if let Err(error) = build(app) {
        log::error!("couldn't create the recording overlay: {error}");
    }
}

fn build(app: &AppHandle) -> tauri::Result<()> {
    build_panel(app)?;
    let store = app.state::<Arc<Store>>().inner().clone();
    let handle = app.clone();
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
        controls: Mutex::default(),
        moves,
        visible: AtomicBool::new(false),
        show_decisions: ShowDecisions::default(),
    });
    track_hover(app)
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
    let (Some(overlay), Ok(panel)) = (app.try_state::<Overlay>(), app.get_webview_panel(LABEL))
    else {
        return;
    };
    let panel = panel.as_panel();
    let y = panel.mouseLocationOutsideOfEventStream().y;
    let mut controls = overlay.controls();
    let hovered = inside && controls.accepts_pointer(y);
    let changed = controls.hovered != hovered;
    controls.hovered = hovered;
    drop(controls);
    panel.setIgnoresMouseEvents(inside && !hovered);
    if changed {
        send_hover(app, hovered);
    }
}

fn snap_on_main_thread(app: &AppHandle, dropped: Point) -> Point {
    let (sender, snapped) = channel();
    let handle = app.clone();
    let queued = app.run_on_main_thread(move || {
        let _ = sender.send(snap(&handle, dropped));
    });
    if let Err(error) = queued {
        log::error!("couldn't move the recording overlay to a side: {error}");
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
                "couldn't read the screens to move the recording overlay to a side: {error}"
            );
            return dropped;
        }
    };
    let snapped = shape::snap_to_side(dropped, MARGIN, &screens);
    if snapped == dropped {
        return dropped;
    }
    let before = overlay.placed().replace(snapped);
    if let Err(error) = set_origin(&window, shape::window_origin(snapped)) {
        log::error!("couldn't move the recording overlay to a side: {error}");
        *overlay.placed() = before;
        return dropped;
    }
    snapped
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
    let anchor = shape::anchor(origin);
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

    fn controls(&self) -> MutexGuard<'_, Controls> {
        self.controls.lock().unwrap_or_else(|e| e.into_inner())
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
        let monitors = window.available_monitors()?;
        let all: Vec<Rect> = monitors.iter().map(screen).collect();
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
        let point = shape::place(saved, MARGIN, &screens, &with_work_areas(&monitors));
        *self.placed() = Some(point);
        set_origin(window, shape::window_origin(point))
    }

    pub(super) fn mute_on_main_thread(&self, muted: bool) {
        self.controls().muted = muted;
    }

    pub(super) fn show_on_main_thread(&self, app: &AppHandle, show: bool) {
        match app.get_webview_panel(LABEL) {
            Ok(panel) if show => panel.show(),
            Ok(panel) => {
                panel.hide();
                panel.set_ignores_mouse_events(false);
                let previous = std::mem::take(&mut *self.controls());
                if previous.hovered {
                    send_hover(app, false);
                }
            }
            Err(error) => {
                log::error!("the recording overlay panel is missing: {error:?}");
                return;
            }
        }
        self.visible.store(show, Ordering::Relaxed);
    }
}
