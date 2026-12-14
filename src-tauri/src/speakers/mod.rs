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
mod tests {
    use std::collections::BTreeSet;
    use std::sync::Arc;

    use super::slack::tests::{huddle, person};
    use super::zoom::tests::{AVA as AVA_TILE, BEN, CY, gallery, window};
    use super::*;
    use crate::store::settings::GROUP_SPEAKERS;

    #[derive(Default)]
    struct State {
        trusted: bool,
        allow_when_asked: bool,
        asked: usize,
        running: BTreeMap<CallApp, Vec<AxNode>>,
        reads: BTreeMap<CallApp, usize>,
        mic: BTreeSet<CallApp>,
        tree: BTreeMap<CallApp, bool>,
        tree_changes: Vec<(CallApp, bool)>,
    }

    #[derive(Clone, Default)]
    struct FakeWindows(Arc<Mutex<State>>);

    impl FakeWindows {
        fn state(&self) -> std::sync::MutexGuard<'_, State> {
            self.0.lock().unwrap()
        }

        fn allowed() -> Self {
            let fake = Self::default();
            fake.state().trusted = true;
            fake
        }

        fn in_zoom(tiles: &[&str]) -> Self {
            let fake = Self::allowed();
            fake.state().running.insert(CallApp::Zoom, window(tiles));
            fake
        }

        fn in_huddle(nodes: Vec<AxNode>) -> Self {
            let fake = Self::allowed();
            {
                let mut state = fake.state();
                state.running.insert(CallApp::Slack, nodes);
                state.mic.insert(CallApp::Slack);
                state.tree.insert(CallApp::Slack, false);
            }
            fake
        }

        fn reads(&self, app: CallApp) -> usize {
            self.state().reads.get(&app).copied().unwrap_or(0)
        }

        fn tree_changes(&self) -> Vec<(CallApp, bool)> {
            self.state().tree_changes.clone()
        }
    }

    impl CallWindows for FakeWindows {
        fn trusted(&self) -> bool {
            self.state().trusted
        }

        fn request(&self) -> bool {
            let mut state = self.state();
            state.asked += 1;
            state.trusted = state.allow_when_asked;
            state.trusted
        }

        fn read(&self, app: CallApp) -> Option<Result<Vec<AxNode>, String>> {
            let mut state = self.state();
            let nodes = state.running.get(&app)?.clone();
            *state.reads.entry(app).or_default() += 1;
            let hidden = app.needs_tree() && state.tree.get(&app) != Some(&true);
            Some(Ok(if hidden { nodes[..1].to_vec() } else { nodes }))
        }

        fn version(&self, app: CallApp) -> String {
            match app {
                CallApp::Zoom => "7.1.9".into(),
                CallApp::Slack => "4.53.292".into(),
            }
        }

        fn holds_microphone(&self, app: CallApp) -> bool {
            self.state().mic.contains(&app)
        }

        fn tree_shown(&self, app: CallApp) -> Option<bool> {
            self.state().tree.get(&app).copied()
        }

        fn show_tree(&self, app: CallApp, on: bool) -> bool {
            let mut state = self.state();
            if !state.running.contains_key(&app) {
                return false;
            }
            state.tree.insert(app, on);
            state.tree_changes.push((app, on));
            true
        }

        fn settle(&self) {}
    }

    const AVA: &str = "Ava Stone, Computer audio unmuted, Video on, active speaker";

    fn poller(
        windows: FakeWindows,
        on: &[CallApp],
        recording: Option<(i64, i64)>,
    ) -> Poller<FakeWindows> {
        let on = on.to_vec();
        Poller::new(
            windows,
            Box::new(move |app| on.contains(&app)),
            Box::new(move || recording),
        )
    }

    fn ticks_every_second(poller: &mut Poller<FakeWindows>, names: &SpeakerNames, count: i64) {
        let recording = std::mem::replace(&mut poller.recording, Box::new(|| None));
        let (meeting, start) = recording().unwrap();
        for second in 0..count {
            poller.recording = Box::new(move || Some((meeting, start + second * 1000)));
            poller.tick(names);
        }
    }

    fn ava_speaking_in_a_huddle() -> Vec<AxNode> {
        huddle(&[
            person("self_U01AAAAAAA", "Dee Lam", false),
            person("U02BBBBBBB", "Ava Stone", true),
            person("U03CCCCCCC", "Ben Ito", false),
        ])
    }

    #[test]
    fn names_segments_from_what_the_window_shows_while_recording() {
        let names = SpeakerNames::default();
        let mut poller = poller(
            FakeWindows::in_zoom(&[AVA]),
            &[CallApp::Zoom],
            Some((7, 11_200)),
        );

        ticks_every_second(&mut poller, &names, 6);

        assert_eq!(names.name_for(7, 10_000, 15_000), Some("Ava Stone".into()));
        assert_eq!(names.name_for(8, 10_000, 15_000), None);
    }

    fn show_in_zoom(windows: &FakeWindows, tiles: &[&str]) {
        windows
            .state()
            .running
            .insert(CallApp::Zoom, gallery(tiles));
    }

    #[test]
    fn names_segments_from_the_order_of_the_zoom_tiles() {
        let names = SpeakerNames::default();
        let windows = FakeWindows::allowed();
        show_in_zoom(&windows, &[AVA_TILE, BEN, CY]);
        let mut poller = poller(windows.clone(), &[CallApp::Zoom], Some((7, 10_200)));
        ticks_every_second(&mut poller, &names, 1);

        show_in_zoom(&windows, &[AVA_TILE, CY, BEN]);
        poller.recording = Box::new(|| Some((7, 11_200)));
        ticks_every_second(&mut poller, &names, 6);

        assert_eq!(names.name_for(7, 10_000, 15_000), Some("Ben Ito".into()));
    }

    #[test]
    fn forgets_the_order_of_the_tiles_between_recordings() {
        for between in [None, Some((8, 0))] {
            let names = SpeakerNames::default();
            let windows = FakeWindows::allowed();
            show_in_zoom(&windows, &[AVA_TILE, BEN, CY]);
            let mut poller = poller(windows.clone(), &[CallApp::Zoom], Some((7, 10_200)));
            poller.tick(&names);

            show_in_zoom(&windows, &[AVA_TILE, CY, BEN]);
            poller.recording = Box::new(move || between);
            poller.tick(&names);
            poller.recording = Box::new(|| Some((7, 11_200)));
            ticks_every_second(&mut poller, &names, 6);

            assert_eq!(names.name_for(7, 10_000, 15_000), None);
        }
    }

    #[test]
    fn never_reads_the_window_with_the_setting_off() {
        let names = SpeakerNames::default();
        let windows = FakeWindows::in_zoom(&[AVA]);
        let mut poller = poller(windows.clone(), &[CallApp::Slack], Some((7, 11_200)));

        ticks_every_second(&mut poller, &names, 3);

        assert_eq!(windows.reads(CallApp::Zoom), 0);
        assert_eq!(names.name_for(7, 10_000, 13_000), None);
    }

    #[test]
    fn never_reads_the_window_without_access() {
        let names = SpeakerNames::default();
        let windows = FakeWindows::in_zoom(&[AVA]);
        windows.state().trusted = false;
        let mut poller = poller(windows.clone(), &[CallApp::Zoom], Some((7, 11_200)));

        ticks_every_second(&mut poller, &names, 3);

        assert_eq!(windows.reads(CallApp::Zoom), 0);
    }

    #[test]
    fn never_reads_the_window_while_not_recording() {
        let names = SpeakerNames::default();
        let windows = FakeWindows::in_zoom(&[AVA]);
        let mut poller = poller(windows.clone(), &[CallApp::Zoom], None);

        poller.tick(&names);

        assert_eq!(windows.reads(CallApp::Zoom), 0);
    }

    #[test]
    fn logs_a_window_it_cannot_read_once_without_names() {
        let names = SpeakerNames::default();
        let windows = FakeWindows::in_zoom(&["Ava Stone, Camera off, speaking now"]);
        let mut poller = poller(windows, &[CallApp::Zoom], Some((7, 11_200)));

        let first = poller.tick(&names);
        let second = poller.tick(&names);

        assert_eq!(
            first.as_deref(),
            Some(
                "couldn't read who is speaking from the Zoom window for meeting 7: no participant tiles in the call window (Zoom 7.1.9)"
            )
        );
        assert_eq!(second, None);
    }

    #[test]
    fn names_huddle_lines_once_the_slack_tree_is_on() {
        let names = SpeakerNames::default();
        let windows = FakeWindows::in_huddle(ava_speaking_in_a_huddle());
        let mut poller = poller(windows.clone(), &[CallApp::Slack], Some((7, 10_200)));

        ticks_every_second(&mut poller, &names, 7);

        assert_eq!(windows.tree_changes(), [(CallApp::Slack, true)]);
        assert_eq!(windows.reads(CallApp::Slack), 6);
        assert_eq!(names.name_for(7, 10_000, 15_000), Some("Ava Stone".into()));
    }

    #[test]
    fn turns_the_slack_tree_off_when_the_setting_turns_off() {
        let names = SpeakerNames::default();
        let windows = FakeWindows::in_huddle(ava_speaking_in_a_huddle());
        let on = Arc::new(Mutex::new(true));
        let setting = Arc::clone(&on);
        let mut poller = Poller::new(
            windows.clone(),
            Box::new(move |app| app == CallApp::Zoom || *setting.lock().unwrap()),
            Box::new(|| Some((7, 10_200))),
        );
        poller.tick(&names);

        *on.lock().unwrap() = false;
        poller.tick(&names);

        assert_eq!(
            windows.tree_changes(),
            [(CallApp::Slack, true), (CallApp::Slack, false)]
        );
    }

    #[test]
    fn logs_a_slack_window_without_a_huddle_area() {
        let names = SpeakerNames::default();
        let windows = FakeWindows::in_huddle(vec![AxNode {
            role: "AXWindow".into(),
            ..AxNode::default()
        }]);
        let mut poller = poller(windows, &[CallApp::Slack], Some((7, 10_200)));

        poller.tick(&names);
        let logged = poller.tick(&names);

        assert_eq!(
            logged.as_deref(),
            Some(
                "couldn't read who is speaking from the Slack window for meeting 7: no call window (Slack 4.53.292)"
            )
        );
    }

    #[test]
    fn never_touches_slack_with_the_setting_off() {
        let names = SpeakerNames::default();
        let windows = FakeWindows::in_huddle(ava_speaking_in_a_huddle());
        let mut poller = poller(windows.clone(), &[CallApp::Zoom], Some((7, 10_200)));

        ticks_every_second(&mut poller, &names, 3);

        assert!(windows.tree_changes().is_empty());
        assert_eq!(windows.reads(CallApp::Slack), 0);
    }

    #[test]
    fn never_turns_on_the_slack_tree_while_not_recording() {
        let names = SpeakerNames::default();
        let windows = FakeWindows::in_huddle(ava_speaking_in_a_huddle());
        let mut poller = poller(windows.clone(), &[CallApp::Slack], None);

        poller.tick(&names);

        assert!(windows.tree_changes().is_empty());
    }

    #[test]
    fn never_turns_on_the_slack_tree_while_slack_leaves_the_microphone_alone() {
        let names = SpeakerNames::default();
        let windows = FakeWindows::in_huddle(ava_speaking_in_a_huddle());
        windows.state().mic.clear();
        let mut poller = poller(windows.clone(), &[CallApp::Slack], Some((7, 10_200)));

        ticks_every_second(&mut poller, &names, 3);

        assert!(windows.tree_changes().is_empty());
        assert_eq!(windows.reads(CallApp::Slack), 0);
    }

    #[test]
    fn turns_the_slack_tree_off_when_the_huddle_or_recording_ends() {
        let names = SpeakerNames::default();
        let windows = FakeWindows::in_huddle(ava_speaking_in_a_huddle());
        let mut huddle_ends = poller(windows.clone(), &[CallApp::Slack], Some((7, 10_200)));
        huddle_ends.tick(&names);
        windows.state().mic.clear();
        huddle_ends.tick(&names);

        let other = FakeWindows::in_huddle(ava_speaking_in_a_huddle());
        let mut recording_ends = poller(other.clone(), &[CallApp::Slack], Some((7, 10_200)));
        recording_ends.tick(&names);
        recording_ends.recording = Box::new(|| None);
        recording_ends.tick(&names);

        assert_eq!(
            windows.tree_changes(),
            [(CallApp::Slack, true), (CallApp::Slack, false)]
        );
        assert_eq!(
            other.tree_changes(),
            [(CallApp::Slack, true), (CallApp::Slack, false)]
        );
    }

    #[test]
    fn leaves_on_a_slack_tree_it_did_not_turn_on() {
        let names = SpeakerNames::default();
        let windows = FakeWindows::in_huddle(ava_speaking_in_a_huddle());
        windows.state().tree.insert(CallApp::Slack, true);
        let mut poller = poller(windows.clone(), &[CallApp::Slack], Some((7, 10_200)));

        poller.tick(&names);
        windows.state().mic.clear();
        poller.tick(&names);

        assert!(windows.tree_changes().is_empty());
        assert_eq!(windows.reads(CallApp::Slack), 1);
    }

    #[test]
    fn names_nobody_while_both_apps_show_a_call() {
        let names = SpeakerNames::default();
        let windows = FakeWindows::in_huddle(ava_speaking_in_a_huddle());
        windows.state().running.insert(
            CallApp::Zoom,
            window(&["Ben Ito, Computer audio unmuted, Video on, active speaker"]),
        );
        let mut poller = poller(windows, &CallApp::ALL, Some((7, 10_200)));

        ticks_every_second(&mut poller, &names, 7);

        assert_eq!(names.name_for(7, 10_000, 15_000), None);
    }

    #[test]
    fn starts_a_new_timeline_for_a_new_meeting() {
        let names = SpeakerNames::default();
        names.record(7, 12_200, Speaking::Other("Ava Stone".into()));

        names.record(8, 30_000, Speaking::Nobody);

        assert_eq!(names.name_for(7, 11_000, 12_000), None);
    }

    fn store_with(on: &[CallApp]) -> Store {
        let store = Store::open_in_memory().unwrap();
        for app in on {
            store.set_switch(app.setting(), true).unwrap();
        }
        store
    }

    #[test]
    fn asks_for_access_when_a_setting_turns_on() {
        let store = store_with(&[]);
        let windows = FakeWindows::default();
        windows.state().allow_when_asked = true;

        let state = set_naming(&store, &windows, CallApp::Slack, true).unwrap();

        assert_eq!(windows.state().asked, 1);
        assert_eq!(
            state,
            SpeakerNaming {
                enabled: true,
                allowed: true
            }
        );
        assert!(store.switch(NAME_SLACK_SPEAKERS).unwrap());
        assert!(!store.switch(NAME_ZOOM_SPEAKERS).unwrap());
    }

    #[test]
    fn reports_access_that_was_denied() {
        let store = store_with(&[]);
        let windows = FakeWindows::default();

        let state = set_naming(&store, &windows, CallApp::Zoom, true).unwrap();

        assert_eq!(
            state,
            SpeakerNaming {
                enabled: true,
                allowed: false
            }
        );
        assert_eq!(naming(&store, &windows, CallApp::Zoom).unwrap(), state);
    }

    #[test]
    fn never_asks_for_access_with_the_setting_off() {
        let store = store_with(&CallApp::ALL);
        let windows = FakeWindows::default();

        for app in CallApp::ALL {
            set_naming(&store, &windows, app, false).unwrap();
            naming(&store, &windows, app).unwrap();
        }

        assert_eq!(windows.state().asked, 0);
        assert!(!store.switch(NAME_ZOOM_SPEAKERS).unwrap());
        assert!(!store.switch(NAME_SLACK_SPEAKERS).unwrap());
    }

    #[test]
    fn turning_off_the_last_call_app_turns_off_voice_groups() {
        let store = store_with(&CallApp::ALL);
        let windows = FakeWindows::allowed();
        crate::voices::job::set_grouping(&store, true).unwrap();

        set_naming(&store, &windows, CallApp::Zoom, false).unwrap();
        assert!(crate::voices::job::grouping(&store).unwrap().enabled);

        set_naming(&store, &windows, CallApp::Slack, false).unwrap();
        assert!(!store.switch(GROUP_SPEAKERS).unwrap());
    }

    #[test]
    fn does_not_ask_again_once_allowed() {
        let store = store_with(&[]);
        let windows = FakeWindows::allowed();

        set_naming(&store, &windows, CallApp::Zoom, true).unwrap();

        assert_eq!(windows.state().asked, 0);
    }

    #[test]
    fn never_reads_window_details_with_the_setting_off() {
        let windows = FakeWindows::in_huddle(ava_speaking_in_a_huddle());

        let details = window_details(&store_with(&[CallApp::Zoom]), &windows, CallApp::Slack);

        assert!(matches!(details, Err(DetailsError::Off(CallApp::Slack))));
        assert_eq!(windows.reads(CallApp::Slack), 0);
        assert!(windows.tree_changes().is_empty());
    }

    #[test]
    fn redacts_the_window_details() {
        let details = window_details(
            &store_with(&[CallApp::Zoom]),
            &FakeWindows::in_zoom(&[AVA]),
            CallApp::Zoom,
        )
        .unwrap();

        assert!(details.starts_with("Zoom 7.1.9\n"));
        assert!(details.contains(
            "AXTabGroup description=\"Text 1, Computer audio unmuted, Video on, active speaker\""
        ));
        assert!(!details.contains("Ava"));
    }

    #[test]
    fn shows_the_slack_tree_only_while_it_copies_the_details() {
        let windows = FakeWindows::in_huddle(ava_speaking_in_a_huddle());

        let details =
            window_details(&store_with(&[CallApp::Slack]), &windows, CallApp::Slack).unwrap();

        assert!(details.starts_with("Slack 4.53.292\n"));
        assert!(details.contains("p-huddle_peer_tile"));
        assert!(!details.contains("Ava") && !details.contains("U02BBBBBBB"));
        assert_eq!(
            windows.tree_changes(),
            [(CallApp::Slack, true), (CallApp::Slack, false)]
        );
    }

    #[test]
    fn leaves_the_slack_tree_on_when_it_was_already_on_for_the_details() {
        let windows = FakeWindows::in_huddle(ava_speaking_in_a_huddle());
        windows.state().tree.insert(CallApp::Slack, true);

        window_details(&store_with(&[CallApp::Slack]), &windows, CallApp::Slack).unwrap();

        assert!(windows.tree_changes().is_empty());
    }

    #[test]
    fn explains_why_there_are_no_window_details() {
        let store = store_with(&CallApp::ALL);
        let windows = FakeWindows::allowed();
        let not_running = window_details(&store, &windows, CallApp::Slack).unwrap_err();
        assert_eq!(
            not_running.to_string(),
            "Slack isn't open, so open a Slack huddle and try again"
        );

        windows.state().trusted = false;
        assert!(matches!(
            window_details(&store, &windows, CallApp::Zoom),
            Err(DetailsError::NotAllowed)
        ));
    }
}
