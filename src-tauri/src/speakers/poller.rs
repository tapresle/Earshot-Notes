use std::collections::{BTreeMap, HashSet};
use std::thread;
use std::time::Duration;

use macos_audio::AxNode;

use super::tiles::{Speaking, Unreadable};
use super::{CallApp, CallWindows, SpeakerNames, slack, zoom};

pub const POLL: Duration = Duration::from_secs(1);

pub type Enabled = Box<dyn Fn(CallApp) -> bool + Send>;
pub type Recording = Box<dyn Fn() -> Option<(i64, i64)> + Send>;

pub struct Poller<W: CallWindows> {
    windows: W,
    enabled: Enabled,
    pub(super) recording: Recording,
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
