pub mod redact;
pub mod slack;
pub mod tile_order;
pub mod tiles;
pub mod timeline;
pub mod zoom;

use std::collections::{BTreeMap, HashSet};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use macos_audio::{AxNode, TreeLimits};
use serde::{Deserialize, Serialize};

use crate::store::settings::{NAME_SLACK_SPEAKERS, NAME_ZOOM_SPEAKERS};
use crate::store::{Store, StoreError};

use tiles::{Speaking, Unreadable};
use timeline::Timeline;

pub const POLL: Duration = Duration::from_secs(1);
pub const TREE_SETTLE: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CallApp {
    Zoom,
    Slack,
}

impl CallApp {
    pub const ALL: [CallApp; 2] = [CallApp::Zoom, CallApp::Slack];

    pub fn name(self) -> &'static str {
        match self {
            CallApp::Zoom => "Zoom",
            CallApp::Slack => "Slack",
        }
    }

    pub fn bundle_id(self) -> &'static str {
        match self {
            CallApp::Zoom => zoom::BUNDLE_ID,
            CallApp::Slack => slack::BUNDLE_ID,
        }
    }

    pub fn setting(self) -> &'static str {
        match self {
            CallApp::Zoom => NAME_ZOOM_SPEAKERS,
            CallApp::Slack => NAME_SLACK_SPEAKERS,
        }
    }

    fn setting_label(self) -> &'static str {
        match self {
            CallApp::Zoom => "Name speakers in Zoom calls",
            CallApp::Slack => "Name speakers in Slack huddles",
        }
    }

    fn call(self) -> &'static str {
        match self {
            CallApp::Zoom => "a Zoom meeting",
            CallApp::Slack => "a Slack huddle",
        }
    }

    pub fn needs_tree(self) -> bool {
        matches!(self, CallApp::Slack)
    }
}

#[derive(Default)]
pub struct SpeakerNames {
    current: Mutex<Option<(i64, Timeline)>>,
}

impl SpeakerNames {
    pub fn record(&self, meeting_id: i64, at_ms: i64, speaking: Speaking) {
        let mut current = self.current.lock().unwrap_or_else(|e| e.into_inner());
        if current.as_ref().map(|(id, _)| *id) != Some(meeting_id) {
            *current = Some((meeting_id, Timeline::default()));
        }
        if let Some((_, timeline)) = current.as_mut() {
            timeline.push(at_ms, speaking);
        }
    }

    pub fn name_for(&self, meeting_id: i64, start_ms: i64, end_ms: i64) -> Option<String> {
        let current = self.current.lock().unwrap_or_else(|e| e.into_inner());
        match current.as_ref() {
            Some((id, timeline)) if *id == meeting_id => timeline.name_for(start_ms, end_ms),
            _ => None,
        }
    }
}

pub trait CallWindows: Send + 'static {
    fn trusted(&self) -> bool;
    fn request(&self) -> bool;
    fn read(&self, app: CallApp) -> Option<Result<Vec<AxNode>, String>>;
    fn version(&self, app: CallApp) -> String;
    fn holds_microphone(&self, app: CallApp) -> bool;
    fn tree_shown(&self, app: CallApp) -> Option<bool>;
    fn show_tree(&self, app: CallApp, on: bool) -> bool;
    fn settle(&self);
}

pub struct MacCallWindows;

fn pid(app: CallApp) -> Option<i32> {
    macos_audio::running_app_pid(app.bundle_id())
}

impl CallWindows for MacCallWindows {
    fn trusted(&self) -> bool {
        macos_audio::accessibility_trusted()
    }

    fn request(&self) -> bool {
        macos_audio::request_accessibility()
    }

    fn read(&self, app: CallApp) -> Option<Result<Vec<AxNode>, String>> {
        pid(app).map(|pid| macos_audio::window_tree(pid, TreeLimits::default()))
    }

    fn version(&self, app: CallApp) -> String {
        pid(app).map(macos_audio::app_version).unwrap_or_default()
    }

    fn holds_microphone(&self, app: CallApp) -> bool {
        match macos_audio::mic_users() {
            Ok(users) => users
                .iter()
                .any(|user| user.bundle_id.starts_with(app.bundle_id())),
            Err(error) => {
                log::debug!("couldn't list the apps using the microphone: {error}");
                false
            }
        }
    }

    fn tree_shown(&self, app: CallApp) -> Option<bool> {
        pid(app).and_then(macos_audio::manual_accessibility)
    }

    fn show_tree(&self, app: CallApp, on: bool) -> bool {
        pid(app).is_some_and(|pid| macos_audio::set_manual_accessibility(pid, on))
    }

    fn settle(&self) {
        thread::sleep(TREE_SETTLE);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeakerNaming {
    pub enabled: bool,
    pub allowed: bool,
}

pub fn naming(
    store: &Store,
    windows: &impl CallWindows,
    app: CallApp,
) -> Result<SpeakerNaming, StoreError> {
    Ok(SpeakerNaming {
        enabled: store.switch(app.setting())?,
        allowed: windows.trusted(),
    })
}

pub fn set_naming(
    store: &Store,
    windows: &impl CallWindows,
    app: CallApp,
    enabled: bool,
) -> Result<SpeakerNaming, StoreError> {
    store.set_switch(app.setting(), enabled)?;
    crate::voices::job::names_changed(store)?;
    let allowed = if enabled {
        windows.trusted() || windows.request()
    } else {
        windows.trusted()
    };
    Ok(SpeakerNaming { enabled, allowed })
}

#[derive(Debug, thiserror::Error)]
pub enum DetailsError {
    #[error("turn on {} first", .0.setting_label())]
    Off(CallApp),
    #[error("allow Earshot Notes in System Settings > Privacy & Security > Accessibility first")]
    NotAllowed,
    #[error("{} isn't open, so open {} and try again", .0.name(), .0.call())]
    NotRunning(CallApp),
    #[error("couldn't read the windows of {}: {}", .0.name(), .1)]
    Unreadable(CallApp, String),
    #[error(transparent)]
    Store(#[from] StoreError),
}

pub fn window_details(
    store: &Store,
    windows: &impl CallWindows,
    app: CallApp,
) -> Result<String, DetailsError> {
    if !store.switch(app.setting())? {
        return Err(DetailsError::Off(app));
    }
    if !windows.trusted() {
        return Err(DetailsError::NotAllowed);
    }
    let turned_on =
        app.needs_tree() && windows.tree_shown(app) != Some(true) && windows.show_tree(app, true);
    if turned_on {
        windows.settle();
    }
    let nodes = windows.read(app);
    if turned_on {
        windows.show_tree(app, false);
    }
    let nodes = nodes
        .ok_or(DetailsError::NotRunning(app))?
        .map_err(|error| DetailsError::Unreadable(app, error))?;
    Ok(redact::redact(&nodes, app.name(), &windows.version(app)))
}

pub type Enabled = Box<dyn Fn(CallApp) -> bool + Send>;
pub type Recording = Box<dyn Fn() -> Option<(i64, i64)> + Send>;

pub struct Poller<W: CallWindows> {
    windows: W,
    enabled: Enabled,
    recording: Recording,
    logged: HashSet<(i64, CallApp, String)>,
    shown: BTreeMap<CallApp, bool>,
    zoom: zoom::Reader,
    meeting: Option<i64>,
}

impl<W: CallWindows> Poller<W> {
    pub fn new(windows: W, enabled: Enabled, recording: Recording) -> Self {
        Self {
            windows,
            enabled,
            recording,
            logged: HashSet::new(),
            shown: BTreeMap::new(),
            zoom: zoom::Reader::default(),
            meeting: None,
        }
    }

    pub fn tick(&mut self, names: &SpeakerNames) -> Option<String> {
        let Some((meeting_id, at_ms)) = (self.recording)() else {
            self.hide_all();
            self.meeting = None;
            return None;
        };
        if self.meeting != Some(meeting_id) {
            self.meeting = Some(meeting_id);
            self.zoom = zoom::Reader::default();
        }
        let apps: Vec<CallApp> = CallApp::ALL
            .into_iter()
            .filter(|app| (self.enabled)(*app))
            .collect();
        for app in CallApp::ALL {
            if !apps.contains(&app) {
                self.hide(app);
            }
        }
        if apps.is_empty() || !self.windows.trusted() {
            self.hide_all();
            return None;
        }
        let mut heard = Vec::new();
        let mut logged = None;
        for app in apps {
            if app.needs_tree() && !self.tree_ready(app) {
                continue;
            }
            let reason = match self.windows.read(app) {
                None => continue,
                Some(Err(error)) => error,
                Some(Ok(nodes)) => match self.speaking(app, &nodes) {
                    Ok(speaking) => {
                        heard.push(speaking);
                        continue;
                    }
                    Err(Unreadable::NoCallWindow) if !app.needs_tree() => continue,
                    Err(unreadable) => unreadable.reason().to_owned(),
                },
            };
            if let Some(message) = self.log_once(meeting_id, app, reason) {
                logged.get_or_insert(message);
            }
        }
        match heard.len() {
            0 => {}
            1 => names.record(meeting_id, at_ms, heard.remove(0)),
            _ => names.record(meeting_id, at_ms, Speaking::Unclear),
        }
        logged
    }

    fn speaking(&mut self, app: CallApp, nodes: &[AxNode]) -> Result<Speaking, Unreadable> {
        match app {
            CallApp::Zoom => self.zoom.read(nodes),
            CallApp::Slack => slack::read(nodes),
        }
    }

    fn tree_ready(&mut self, app: CallApp) -> bool {
        if !self.windows.holds_microphone(app) {
            self.hide(app);
            return false;
        }
        if self.shown.contains_key(&app) {
            return true;
        }
        if self.windows.tree_shown(app) == Some(true) {
            self.shown.insert(app, false);
            return true;
        }
        if self.windows.show_tree(app, true) {
            self.shown.insert(app, true);
        }
        false
    }

    fn hide(&mut self, app: CallApp) {
        if self.shown.remove(&app) == Some(true) {
            self.windows.show_tree(app, false);
        }
    }

    fn hide_all(&mut self) {
        for app in CallApp::ALL {
            self.hide(app);
        }
    }

    fn log_once(&mut self, meeting_id: i64, app: CallApp, reason: String) -> Option<String> {
        if !self.logged.insert((meeting_id, app, reason.clone())) {
            return None;
        }
        let name = app.name();
        let message = format!(
            "couldn't read who is speaking from the {name} window for meeting {meeting_id}: {reason} ({name} {})",
            self.windows.version(app)
        );
        log::warn!("{message}");
        Some(message)
    }

    pub fn spawn(mut self, names: std::sync::Arc<SpeakerNames>) -> std::io::Result<()> {
        thread::Builder::new()
            .name("speaker-names".into())
            .spawn(move || {
                loop {
                    let _ = self.tick(&names);
                    thread::sleep(POLL);
                }
            })
            .map(drop)
    }
}

#[cfg(test)]
mod tests;
