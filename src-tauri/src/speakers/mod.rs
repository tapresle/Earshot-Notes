pub mod redact;
pub mod timeline;
pub mod zoom;

use std::collections::HashSet;
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use macos_audio::{AxNode, TreeLimits};
use serde::Serialize;

use crate::store::settings::NAME_ZOOM_SPEAKERS;
use crate::store::{Store, StoreError};

use timeline::Timeline;
use zoom::{Speaking, Unreadable};

pub const POLL: Duration = Duration::from_secs(1);
pub const APP_NAME: &str = "Zoom";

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

pub trait CallWindow: Send + 'static {
    fn trusted(&self) -> bool;
    fn request(&self) -> bool;
    fn read(&self) -> Option<Result<Vec<AxNode>, String>>;
    fn version(&self) -> String;
}

pub struct ZoomWindow;

impl ZoomWindow {
    fn pid() -> Option<i32> {
        macos_audio::running_app_pid(zoom::BUNDLE_ID)
    }
}

impl CallWindow for ZoomWindow {
    fn trusted(&self) -> bool {
        macos_audio::accessibility_trusted()
    }

    fn request(&self) -> bool {
        macos_audio::request_accessibility()
    }

    fn read(&self) -> Option<Result<Vec<AxNode>, String>> {
        Self::pid().map(|pid| macos_audio::window_tree(pid, TreeLimits::default()))
    }

    fn version(&self) -> String {
        Self::pid()
            .map(macos_audio::app_version)
            .unwrap_or_default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ZoomSpeakers {
    pub enabled: bool,
    pub allowed: bool,
}

pub fn zoom_speakers(store: &Store, window: &impl CallWindow) -> Result<ZoomSpeakers, StoreError> {
    Ok(ZoomSpeakers {
        enabled: store.switch(NAME_ZOOM_SPEAKERS)?,
        allowed: window.trusted(),
    })
}

pub fn set_zoom_speakers(
    store: &Store,
    window: &impl CallWindow,
    enabled: bool,
) -> Result<ZoomSpeakers, StoreError> {
    store.set_switch(NAME_ZOOM_SPEAKERS, enabled)?;
    let allowed = if enabled {
        window.trusted() || window.request()
    } else {
        window.trusted()
    };
    Ok(ZoomSpeakers { enabled, allowed })
}

#[derive(Debug, thiserror::Error)]
pub enum DetailsError {
    #[error("turn on Name speakers in Zoom calls first")]
    Off,
    #[error("allow Earshot Notes in System Settings > Privacy & Security > Accessibility first")]
    NotAllowed,
    #[error("Zoom isn't open, so open a Zoom meeting and try again")]
    NotRunning,
    #[error("couldn't read Zoom's windows: {0}")]
    Unreadable(String),
    #[error(transparent)]
    Store(#[from] StoreError),
}

pub fn window_details(store: &Store, window: &impl CallWindow) -> Result<String, DetailsError> {
    if !store.switch(NAME_ZOOM_SPEAKERS)? {
        return Err(DetailsError::Off);
    }
    if !window.trusted() {
        return Err(DetailsError::NotAllowed);
    }
    let nodes = window
        .read()
        .ok_or(DetailsError::NotRunning)?
        .map_err(DetailsError::Unreadable)?;
    Ok(redact::redact(&nodes, APP_NAME, &window.version()))
}

pub type Enabled = Box<dyn Fn() -> bool + Send>;
pub type Recording = Box<dyn Fn() -> Option<(i64, i64)> + Send>;

pub struct Poller<W: CallWindow> {
    window: W,
    enabled: Enabled,
    recording: Recording,
    logged: HashSet<(i64, String)>,
}

impl<W: CallWindow> Poller<W> {
    pub fn new(window: W, enabled: Enabled, recording: Recording) -> Self {
        Self {
            window,
            enabled,
            recording,
            logged: HashSet::new(),
        }
    }

    pub fn tick(&mut self, names: &SpeakerNames) -> Option<String> {
        let (meeting_id, at_ms) = (self.recording)()?;
        if !(self.enabled)() || !self.window.trusted() {
            return None;
        }
        let reason = match self.window.read()? {
            Err(error) => error,
            Ok(nodes) => match zoom::read(&nodes) {
                Ok(speaking) => {
                    names.record(meeting_id, at_ms, speaking);
                    return None;
                }
                Err(Unreadable::NoMeetingWindow) => return None,
                Err(unreadable) => unreadable.reason().to_owned(),
            },
        };
        if !self.logged.insert((meeting_id, reason.clone())) {
            return None;
        }
        let message = format!(
            "couldn't read who is speaking from the Zoom window for meeting {meeting_id}: {reason} (Zoom {})",
            self.window.version()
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
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use super::zoom::tests::window;
    use super::*;

    #[derive(Clone, Default)]
    struct FakeWindow {
        trusted: Arc<AtomicBool>,
        allow_when_asked: Arc<AtomicBool>,
        asked: Arc<AtomicUsize>,
        running: Arc<AtomicBool>,
        reads: Arc<AtomicUsize>,
        tiles: Arc<Mutex<Vec<&'static str>>>,
    }

    impl FakeWindow {
        fn in_meeting(tiles: &[&'static str]) -> Self {
            let fake = Self::default();
            fake.trusted.store(true, Ordering::SeqCst);
            fake.running.store(true, Ordering::SeqCst);
            *fake.tiles.lock().unwrap() = tiles.to_vec();
            fake
        }
    }

    impl CallWindow for FakeWindow {
        fn trusted(&self) -> bool {
            self.trusted.load(Ordering::SeqCst)
        }

        fn request(&self) -> bool {
            self.asked.fetch_add(1, Ordering::SeqCst);
            let allowed = self.allow_when_asked.load(Ordering::SeqCst);
            self.trusted.store(allowed, Ordering::SeqCst);
            allowed
        }

        fn read(&self) -> Option<Result<Vec<AxNode>, String>> {
            if !self.running.load(Ordering::SeqCst) {
                return None;
            }
            self.reads.fetch_add(1, Ordering::SeqCst);
            Some(Ok(window(&self.tiles.lock().unwrap())))
        }

        fn version(&self) -> String {
            "7.1.9".into()
        }
    }

    const AVA: &str = "Ava Stone, Computer audio unmuted, Video on, active speaker";

    fn poller(
        window: FakeWindow,
        enabled: bool,
        recording: Option<(i64, i64)>,
    ) -> Poller<FakeWindow> {
        Poller::new(
            window,
            Box::new(move || enabled),
            Box::new(move || recording),
        )
    }

    fn ticks_every_second(poller: &mut Poller<FakeWindow>, names: &SpeakerNames, count: i64) {
        let recording = std::mem::replace(&mut poller.recording, Box::new(|| None));
        let (meeting, start) = recording().unwrap();
        for second in 0..count {
            poller.recording = Box::new(move || Some((meeting, start + second * 1000)));
            poller.tick(names);
        }
    }

    #[test]
    fn names_segments_from_what_the_window_shows_while_recording() {
        let names = SpeakerNames::default();
        let mut poller = poller(FakeWindow::in_meeting(&[AVA]), true, Some((7, 11_200)));

        ticks_every_second(&mut poller, &names, 6);

        assert_eq!(names.name_for(7, 10_000, 15_000), Some("Ava Stone".into()));
        assert_eq!(names.name_for(8, 10_000, 15_000), None);
    }

    #[test]
    fn never_reads_the_window_with_the_setting_off() {
        let names = SpeakerNames::default();
        let window = FakeWindow::in_meeting(&[AVA]);
        let mut poller = poller(window.clone(), false, Some((7, 11_200)));

        ticks_every_second(&mut poller, &names, 3);

        assert_eq!(window.reads.load(Ordering::SeqCst), 0);
        assert_eq!(names.name_for(7, 10_000, 13_000), None);
    }

    #[test]
    fn never_reads_the_window_without_access() {
        let names = SpeakerNames::default();
        let window = FakeWindow::in_meeting(&[AVA]);
        window.trusted.store(false, Ordering::SeqCst);
        let mut poller = poller(window.clone(), true, Some((7, 11_200)));

        ticks_every_second(&mut poller, &names, 3);

        assert_eq!(window.reads.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn never_reads_the_window_while_not_recording() {
        let names = SpeakerNames::default();
        let window = FakeWindow::in_meeting(&[AVA]);
        let mut poller = poller(window.clone(), true, None);

        poller.tick(&names);

        assert_eq!(window.reads.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn logs_a_window_it_cannot_read_once_without_names() {
        let names = SpeakerNames::default();
        let window = FakeWindow::in_meeting(&["Ava Stone, Camera off, speaking now"]);
        let mut poller = poller(window, true, Some((7, 11_200)));

        let first = poller.tick(&names);
        let second = poller.tick(&names);

        assert_eq!(
            first.as_deref(),
            Some(
                "couldn't read who is speaking from the Zoom window for meeting 7: no video tiles in the meeting window (Zoom 7.1.9)"
            )
        );
        assert_eq!(second, None);
    }

    #[test]
    fn starts_a_new_timeline_for_a_new_meeting() {
        let names = SpeakerNames::default();
        names.record(7, 12_200, Speaking::Other("Ava Stone".into()));

        names.record(8, 30_000, Speaking::Nobody);

        assert_eq!(names.name_for(7, 11_000, 12_000), None);
    }

    fn store_with_setting(on: bool) -> Store {
        let store = Store::open_in_memory().unwrap();
        store.set_switch(NAME_ZOOM_SPEAKERS, on).unwrap();
        store
    }

    #[test]
    fn asks_for_access_when_the_setting_turns_on() {
        let store = store_with_setting(false);
        let window = FakeWindow::default();
        window.allow_when_asked.store(true, Ordering::SeqCst);

        let state = set_zoom_speakers(&store, &window, true).unwrap();

        assert_eq!(window.asked.load(Ordering::SeqCst), 1);
        assert_eq!(
            state,
            ZoomSpeakers {
                enabled: true,
                allowed: true
            }
        );
        assert!(store.switch(NAME_ZOOM_SPEAKERS).unwrap());
    }

    #[test]
    fn reports_access_that_was_denied() {
        let store = store_with_setting(false);
        let window = FakeWindow::default();

        let state = set_zoom_speakers(&store, &window, true).unwrap();

        assert_eq!(
            state,
            ZoomSpeakers {
                enabled: true,
                allowed: false
            }
        );
        assert_eq!(zoom_speakers(&store, &window).unwrap(), state);
    }

    #[test]
    fn never_asks_for_access_with_the_setting_off() {
        let store = store_with_setting(true);
        let window = FakeWindow::default();

        set_zoom_speakers(&store, &window, false).unwrap();
        zoom_speakers(&store, &window).unwrap();

        assert_eq!(window.asked.load(Ordering::SeqCst), 0);
        assert!(!store.switch(NAME_ZOOM_SPEAKERS).unwrap());
    }

    #[test]
    fn does_not_ask_again_once_allowed() {
        let store = store_with_setting(false);
        let window = FakeWindow::in_meeting(&[AVA]);

        set_zoom_speakers(&store, &window, true).unwrap();

        assert_eq!(window.asked.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn never_reads_window_details_with_the_setting_off() {
        let window = FakeWindow::in_meeting(&[AVA]);

        let details = window_details(&store_with_setting(false), &window);

        assert!(matches!(details, Err(DetailsError::Off)));
        assert_eq!(window.reads.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn redacts_the_window_details() {
        let details =
            window_details(&store_with_setting(true), &FakeWindow::in_meeting(&[AVA])).unwrap();

        assert!(details.starts_with("Zoom 7.1.9\n"));
        assert!(details.contains(
            "AXTabGroup description=\"Text 1, Computer audio unmuted, Video on, active speaker\""
        ));
        assert!(!details.contains("Ava"));
    }

    #[test]
    fn explains_why_there_are_no_window_details() {
        let store = store_with_setting(true);
        let window = FakeWindow::in_meeting(&[AVA]);
        window.running.store(false, Ordering::SeqCst);
        assert!(matches!(
            window_details(&store, &window),
            Err(DetailsError::NotRunning)
        ));

        window.trusted.store(false, Ordering::SeqCst);
        assert!(matches!(
            window_details(&store, &window),
            Err(DetailsError::NotAllowed)
        ));
    }
}
