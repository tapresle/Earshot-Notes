use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use tauri::{
    App, AppHandle, LogicalSize, Manager, PhysicalPosition, Size, WebviewUrl, WebviewWindow,
};
use tauri_nspanel::{
    CollectionBehavior, ManagerExt, PanelBuilder, PanelLevel, StyleMask, tauri_panel,
};

use super::LABEL;
use super::placement::{self, Point, Rect, Screens};
use super::saver::save_when_still;
use crate::store::Store;
use crate::store::settings::RECORDING_OVERLAY_POSITION;

const WIDTH: f64 = 48.0;
const HEIGHT: f64 = 96.0;
const MARGIN: f64 = 8.0;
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
}

pub fn create(app: &App) -> tauri::Result<()> {
    PanelBuilder::<_, OverlayPanel>::new(app.handle(), LABEL)
        .url(WebviewUrl::App("overlay.html".into()))
        .title("Earshot Notes recording")
        .size(Size::Logical(LogicalSize::new(WIDTH, HEIGHT)))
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
    let (moves, positions) = channel();
    thread::Builder::new()
        .name("overlay-position".into())
        .spawn(move || save_when_still(positions, QUIET_AFTER_DRAG, |p| save(&store, p)))?;
    app.manage(Overlay {
        placed: Mutex::new(None),
        moves,
    });
    Ok(())
}

fn save(store: &Store, position: Point) {
    let text = placement::format(position);
    if let Err(error) = store.set_setting(RECORDING_OVERLAY_POSITION, Some(&text)) {
        log::error!("couldn't save where the recording overlay is: {error}");
    }
}

pub fn moved(app: &AppHandle, position: PhysicalPosition<i32>) {
    let Some(overlay) = app.try_state::<Overlay>() else {
        return;
    };
    let position = Point {
        x: position.x,
        y: position.y,
    };
    if *overlay.placed() == Some(position) {
        return;
    }
    if overlay.moves.send(position).is_err() {
        log::error!("couldn't save where the recording overlay is: the saver stopped");
    }
}

impl Overlay {
    fn placed(&self) -> std::sync::MutexGuard<'_, Option<Point>> {
        self.placed.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(super) fn show(&self, app: &AppHandle, store: &Store) {
        let Some(window) = app.get_webview_window(LABEL) else {
            log::error!("the recording overlay window is missing");
            return;
        };
        match self.place(&window, store) {
            Ok(()) => on_panel(app, |panel| panel.show()),
            Err(error) => log::error!("couldn't place the recording overlay: {error}"),
        }
    }

    pub(super) fn hide(&self, app: &AppHandle) {
        on_panel(app, |panel| panel.hide());
    }

    fn place(&self, window: &WebviewWindow, store: &Store) -> tauri::Result<()> {
        let Some(main) = window.primary_monitor()? else {
            log::warn!("couldn't find the main screen; the recording overlay stays where it was");
            return Ok(());
        };
        let all: Vec<Rect> = window.available_monitors()?.iter().map(rect).collect();
        let screens = Screens {
            main_work_area: work_area(&main),
            all: &all,
        };
        let size = window.outer_size()?;
        let saved = store
            .setting(RECORDING_OVERLAY_POSITION)
            .unwrap_or_else(|error| {
                log::error!("couldn't read where the recording overlay was: {error}");
                None
            })
            .as_deref()
            .and_then(placement::parse);
        let point = placement::place(
            saved,
            placement::Size {
                width: size.width,
                height: size.height,
            },
            (MARGIN * main.scale_factor()).round() as u32,
            &screens,
        );
        *self.placed() = Some(point);
        window.set_position(PhysicalPosition::new(point.x, point.y))
    }
}

fn on_panel(app: &AppHandle, work: fn(&dyn tauri_nspanel::Panel)) {
    let handle = app.clone();
    let result = app.run_on_main_thread(move || match handle.get_webview_panel(LABEL) {
        Ok(panel) => work(panel.as_ref()),
        Err(error) => log::error!("the recording overlay panel is missing: {error:?}"),
    });
    if let Err(error) = result {
        log::warn!("couldn't show or hide the recording overlay: {error}");
    }
}

fn rect(monitor: &tauri::Monitor) -> Rect {
    Rect {
        origin: Point {
            x: monitor.position().x,
            y: monitor.position().y,
        },
        size: placement::Size {
            width: monitor.size().width,
            height: monitor.size().height,
        },
    }
}

fn work_area(monitor: &tauri::Monitor) -> Rect {
    let area = monitor.work_area();
    Rect {
        origin: Point {
            x: area.position.x,
            y: area.position.y,
        },
        size: placement::Size {
            width: area.size.width,
            height: area.size.height,
        },
    }
}
