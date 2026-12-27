use std::sync::{Arc, Mutex};

use tauri::image::Image;
use tauri::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tauri::tray::{TrayIcon, TrayIconBuilder};
use tauri::{App, AppHandle, Emitter, Manager, Wry};

use crate::commands::{CommandResult, recording};
use crate::recording::{Recorder, SourceProblem};
use crate::store::Source;
use crate::window;

const TOGGLE: &str = "toggle-recording";
const OPEN: &str = "open-window";
const QUIT: &str = "quit";

const IDLE_ICON: Image<'static> = tauri::include_image!("icons/tray/idle.png");
const RECORDING_ICON: Image<'static> = tauri::include_image!("icons/tray/recording.png");

#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Idle,
    Recording {
        missing: Vec<SourceProblem>,
        muted: bool,
    },
    Failed(String),
}

#[derive(Debug, PartialEq)]
struct View {
    status: String,
    detail: Option<String>,
    toggle: &'static str,
    recording: bool,
}

fn sentence(message: &str) -> String {
    let mut chars = message.chars();
    let first = chars
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_default();
    let mut text = first + chars.as_str();
    if !text.ends_with(['.', '?', '!']) {
        text.push('.');
    }
    text
}

impl Status {
    fn with_mute(self, muted: bool) -> Status {
        match self {
            Status::Recording { missing, .. } => Status::Recording { missing, muted },
            other => other,
        }
    }
}

fn view(status: &Status) -> View {
    match status {
        Status::Idle => View {
            status: "Not recording".into(),
            detail: None,
            toggle: "Start recording",
            recording: false,
        },
        Status::Recording { missing, muted } => {
            let lacks = |source| missing.iter().any(|p: &SourceProblem| p.source == source);
            View {
                status: if *muted {
                    "Recording. Your microphone is muted in Earshot Notes".into()
                } else if lacks(Source::Them) {
                    "Recording your microphone only".into()
                } else if lacks(Source::Me) {
                    "Recording system audio only".into()
                } else {
                    "Recording".into()
                },
                detail: (!missing.is_empty()).then(|| {
                    missing
                        .iter()
                        .map(|p| sentence(&p.message))
                        .collect::<Vec<_>>()
                        .join(" ")
                }),
                toggle: "Stop recording",
                recording: true,
            }
        }
        Status::Failed(message) => View {
            status: "Couldn't start recording".into(),
            detail: Some(sentence(message)),
            toggle: "Start recording",
            recording: false,
        },
    }
}

struct Tray {
    icon: TrayIcon,
    menu: Menu<Wry>,
    status: MenuItem<Wry>,
    detail: MenuItem<Wry>,
    detail_shown: bool,
    toggle: MenuItem<Wry>,
    shown: Status,
}

pub fn create(app: &App) -> tauri::Result<()> {
    let initial = view(&Status::Idle);
    let status = MenuItem::with_id(app, "status", &initial.status, false, None::<&str>)?;
    let detail = MenuItem::with_id(app, "detail", "", false, None::<&str>)?;
    let toggle = MenuItem::with_id(app, TOGGLE, initial.toggle, false, None::<&str>)?;
    let open = MenuItem::with_id(app, OPEN, "Open Earshot Notes", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, QUIT, "Quit Earshot Notes", true, Some("CmdOrCtrl+Q"))?;
    let menu = Menu::with_items(
        app,
        &[
            &status,
            &PredefinedMenuItem::separator(app)?,
            &toggle,
            &open,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;
    let icon = TrayIconBuilder::with_id("main")
        .icon_templated(IDLE_ICON)
        .tooltip("Earshot Notes")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(on_menu_event)
        .build(app)?;
    app.manage(Mutex::new(Tray {
        icon,
        menu,
        status,
        detail,
        detail_shown: false,
        toggle,
        shown: Status::Idle,
    }));
    Ok(())
}

pub fn allow_recording(app: &AppHandle) {
    let Some(tray) = app.try_state::<Mutex<Tray>>() else {
        return;
    };
    let tray = tray.lock().unwrap_or_else(|e| e.into_inner());
    if let Err(error) = tray.toggle.set_enabled(true) {
        log::warn!("couldn't turn on recording in the menu bar: {error}");
    }
}

pub fn show_status(app: &AppHandle, status: Status) {
    let Some(tray) = app.try_state::<Mutex<Tray>>() else {
        return;
    };
    let mut tray = tray.lock().unwrap_or_else(|e| e.into_inner());
    tray.show_status(status);
}

pub fn show_mute(app: &AppHandle) {
    let Some(tray) = app.try_state::<Mutex<Tray>>() else {
        return;
    };
    let mut tray = tray.lock().unwrap_or_else(|e| e.into_inner());
    let muted = app.state::<Arc<Recorder>>().muted();
    let status = tray.shown.clone().with_mute(muted);
    tray.show_status(status);
}

impl Tray {
    fn show_status(&mut self, status: Status) {
        if let Err(error) = self.show(&view(&status)) {
            log::warn!("couldn't update the menu bar icon: {error}");
        }
        self.shown = status;
    }

    fn show(&mut self, view: &View) -> tauri::Result<()> {
        self.status.set_text(&view.status)?;
        match (&view.detail, self.detail_shown) {
            (Some(detail), _) => {
                self.detail.set_text(detail)?;
                if !self.detail_shown {
                    self.menu.insert(&self.detail, 1)?;
                    self.detail_shown = true;
                }
            }
            (None, true) => {
                self.menu.remove(&self.detail)?;
                self.detail_shown = false;
            }
            (None, false) => {}
        }
        self.toggle.set_text(view.toggle)?;
        let icon = if view.recording {
            RECORDING_ICON
        } else {
            IDLE_ICON
        };
        self.icon.set_icon_templated(Some(icon))
    }
}

fn on_menu_event(app: &AppHandle, event: MenuEvent) {
    match event.id().as_ref() {
        TOGGLE => {
            let app = app.clone();
            tauri::async_runtime::spawn_blocking(move || toggle_recording(&app));
        }
        OPEN => window::show(app),
        QUIT => app.exit(0),
        _ => {}
    }
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct MeetingOpen {
    meeting_id: i64,
}

fn toggle_recording(app: &AppHandle) {
    if app.state::<Arc<Recorder>>().active_meeting().is_some() {
        if let Err(error) = stop_and_open_meeting(app) {
            log::error!(
                "couldn't stop recording from the menu bar: {}",
                error.message
            );
        }
        return;
    }
    match recording::record_new_meeting(app, "") {
        Ok(meeting_id) => log::info!("started recording meeting {meeting_id} from the menu bar"),
        Err(message) => {
            log::error!("couldn't start recording from the menu bar: {message}");
            show_status(app, Status::Failed(message));
        }
    }
}

pub(crate) fn stop_and_open_meeting(app: &AppHandle) -> CommandResult<()> {
    let stopped = recording::stop(app)?;
    open_stopped_meeting(app, stopped);
    Ok(())
}

fn open_stopped_meeting(app: &AppHandle, stopped: Option<i64>) {
    let Some(meeting_id) = stopped else {
        return;
    };
    window::show(app);
    if let Err(error) = app.emit(crate::events::MEETING_OPEN, MeetingOpen { meeting_id }) {
        log::warn!("couldn't tell the UI to open meeting {meeting_id}: {error}");
    }
}

#[cfg(test)]
mod tests;
