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

use super::LABEL;
use super::placement::{self, Point, Rect, Screens};
use super::saver::save_when_still;
use super::show_decisions::ShowDecisions;
use crate::store::Store;
use crate::store::settings::RECORDING_OVERLAY_POSITION;

const SIZE: placement::Size = placement::Size {
    width: 34,
    height: 34,
};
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
                |dropped| save(&store, snap(&handle, dropped)),
            )
        })?;
    app.manage(Overlay {
        placed: Mutex::new(None),
        moves,
        visible: AtomicBool::new(false),
        show_decisions: ShowDecisions::default(),
    });
    Ok(())
}

fn snap(app: &AppHandle, dropped: Point) -> Point {
    let (Some(overlay), Some(window)) = (app.try_state::<Overlay>(), app.get_webview_window(LABEL))
    else {
        return dropped;
    };
    let screens = match window.available_monitors() {
        Ok(monitors) => monitors
            .iter()
            .map(|monitor| placement::Screen {
                frame: screen(monitor),
                work_area: work_area(monitor),
            })
            .collect::<Vec<_>>(),
        Err(error) => {
            log::warn!(
                "couldn't read the screens to move the recording overlay to an edge: {error}"
            );
            return dropped;
        }
    };
    let snapped = placement::snap_to_edge(dropped, SIZE, MARGIN, &screens);
    if snapped == dropped {
        return dropped;
    }
    let before = overlay.placed().replace(snapped);
    if let Err(error) = window.set_position(LogicalPosition::new(snapped.x, snapped.y)) {
        log::error!("couldn't move the recording overlay to an edge: {error}");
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
    let Some(overlay) = window.try_state::<Overlay>() else {
        return;
    };
    let now = window
        .outer_position()
        .and_then(|pixels| Ok((pixels, window.scale_factor()?)));
    let (pixels, scale) = match now {
        Ok(now) => now,
        Err(error) => {
            log::warn!("couldn't read where the recording overlay moved: {error}");
            return;
        }
    };
    let position = Point::from_pixels(pixels.x, pixels.y, scale);
    if *overlay.placed() == Some(position) {
        return;
    }
    if overlay.moves.send(position).is_err() {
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
        window.set_position(LogicalPosition::new(point.x, point.y))
    }

    pub(super) fn show_on_main_thread(&self, app: &AppHandle, show: bool) {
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
