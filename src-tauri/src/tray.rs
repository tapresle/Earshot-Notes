use std::sync::{Arc, Mutex};

use tauri::image::Image;
use tauri::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tauri::tray::{TrayIcon, TrayIconBuilder};
use tauri::{App, AppHandle, Emitter, Manager, Wry};

use crate::commands::recording;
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
    Recording { missing: Vec<SourceProblem> },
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

fn view(status: &Status) -> View {
    match status {
        Status::Idle => View {
            status: "Not recording".into(),
            detail: None,
            toggle: "Start recording",
            recording: false,
        },
        Status::Recording { missing } => {
            let lacks = |source| missing.iter().any(|p: &SourceProblem| p.source == source);
            View {
                status: if lacks(Source::Them) {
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
}

pub fn create(app: &App) -> tauri::Result<()> {
    let initial = view(&Status::Idle);
    let status = MenuItem::with_id(app, "status", &initial.status, false, None::<&str>)?;
    let detail = MenuItem::with_id(app, "detail", "", false, None::<&str>)?;
    let toggle = MenuItem::with_id(app, TOGGLE, initial.toggle, true, None::<&str>)?;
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
        .icon(IDLE_ICON)
        .icon_as_template(true)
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
    }));
    Ok(())
}

pub fn show_status(app: &AppHandle, status: Status) {
    let Some(tray) = app.try_state::<Mutex<Tray>>() else {
        return;
    };
    let mut tray = tray.lock().unwrap_or_else(|e| e.into_inner());
    let view = view(&status);
    if let Err(error) = tray.show(&view) {
        log::warn!("couldn't update the menu bar icon: {error}");
    }
}

impl Tray {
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
        self.icon.set_icon(Some(icon))?;
        self.icon.set_icon_as_template(true)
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
        match recording::stop(app) {
            Ok(stopped) => open_stopped_meeting(app, stopped),
            Err(error) => log::error!(
                "couldn't stop recording from the menu bar: {}",
                error.message
            ),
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

fn open_stopped_meeting(app: &AppHandle, stopped: Option<i64>) {
    let Some(meeting_id) = stopped else {
        return;
    };
    window::show(app);
    if let Err(error) = app.emit("meeting:open", MeetingOpen { meeting_id }) {
        log::warn!("couldn't tell the UI to open meeting {meeting_id}: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn problem(source: Source, message: &str) -> SourceProblem {
        SourceProblem {
            source,
            message: message.into(),
        }
    }

    #[test]
    fn sends_the_meeting_to_open_in_the_shape_the_window_reads() {
        let window: serde_json::Value =
            serde_json::from_str(include_str!("../tests/fixtures/shared/meeting-open.json"))
                .unwrap();
        let meeting_id = window["meetingId"].as_i64().unwrap();

        let payload = serde_json::to_value(MeetingOpen { meeting_id }).unwrap();

        assert_eq!(payload, window);
    }

    #[test]
    fn writes_each_fragment_as_the_window_does() {
        let cases: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("../tests/fixtures/shared/sentence.json")).unwrap();

        for case in cases {
            let fragment = case["fragment"].as_str().unwrap();
            assert_eq!(
                sentence(fragment),
                case["sentence"].as_str().unwrap(),
                "{fragment:?}"
            );
        }
    }

    #[test]
    fn offers_to_start_when_idle() {
        assert_eq!(
            view(&Status::Idle),
            View {
                status: "Not recording".into(),
                detail: None,
                toggle: "Start recording",
                recording: false,
            }
        );
    }

    #[test]
    fn offers_to_stop_and_shows_the_recording_icon_while_recording() {
        let both = view(&Status::Recording { missing: vec![] });
        assert_eq!(
            (
                both.status.as_str(),
                both.detail,
                both.toggle,
                both.recording
            ),
            ("Recording", None, "Stop recording", true)
        );
    }

    #[test]
    fn says_which_side_is_missing_and_why() {
        let without_system = view(&Status::Recording {
            missing: vec![problem(
                Source::Them,
                "system audio recording is off, so only your side is transcribed",
            )],
        });
        assert_eq!(without_system.status, "Recording your microphone only");
        assert_eq!(
            without_system.detail.as_deref(),
            Some("System audio recording is off, so only your side is transcribed.")
        );
        let without_mic = view(&Status::Recording {
            missing: vec![problem(Source::Me, "no microphone is available")],
        });
        assert_eq!(without_mic.status, "Recording system audio only");
        assert_eq!(
            without_mic.detail.as_deref(),
            Some("No microphone is available.")
        );
    }

    #[test]
    fn explains_a_failed_start_and_offers_to_try_again() {
        let failed = view(&Status::Failed("microphone access is off".into()));
        assert_eq!(failed.status, "Couldn't start recording");
        assert_eq!(failed.detail.as_deref(), Some("Microphone access is off."));
        assert_eq!(
            (failed.toggle, failed.recording),
            ("Start recording", false)
        );
    }
}
