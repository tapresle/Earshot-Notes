//! Notices calls by watching which apps use the microphone (#28). Any app
//! other than Earshot Notes that holds the microphone for [`HOLD`] counts as a
//! call; the recording it started stops [`RELEASE`] after that app quits or
//! lets go of the microphone.

use std::collections::HashMap;
use std::time::{Duration, Instant};

/// How long an app must hold the microphone before it counts as a call, so
/// Siri, dictation, and voice search, which open it briefly, never do.
pub const HOLD: Duration = Duration::from_secs(3);
/// How long after the calling app lets go of the microphone the recording
/// stops, so a brief release, such as a switch to another microphone, doesn't
/// end it.
pub const RELEASE: Duration = Duration::from_secs(5);

/// System speech services that hold the microphone without being a call.
const EXCLUDED_BUNDLES: &[&str] = &[
    "com.apple.assistantd",
    "com.apple.Siri",
    "com.apple.corespeechd",
    "com.apple.SpeechRecognitionCore.speechrecognitiond",
    "com.apple.SpeechRecognitionCore.brokerd",
];

/// An app that is using microphone input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MicUser {
    pub pid: i32,
    pub bundle_id: String,
    /// The name to show, such as "Zoom" or "Google Chrome".
    pub name: String,
}

/// What the detector wants done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// A call started in this app; record it.
    Start(MicUser),
    /// The call that started this meeting's recording ended; stop it.
    Stop(i64),
}

/// The call being followed, whether or not Earshot Notes is recording it.
struct Call {
    pid: i32,
    /// The meeting this call's recording belongs to; `None` when the call
    /// didn't start a recording, for example because one was already running.
    meeting: Option<i64>,
    released_at: Option<Instant>,
}

/// Turns snapshots of the apps using the microphone into start and stop actions.
pub struct Detector {
    own_pid: i32,
    own_bundle: &'static str,
    hold: Duration,
    release: Duration,
    /// When each app that might be starting a call was first seen holding the microphone.
    holding_since: HashMap<i32, Instant>,
    call: Option<Call>,
}

impl Detector {
    /// A detector that ignores this process and the app's bundle.
    pub fn new(own_pid: i32, own_bundle: &'static str) -> Self {
        Self {
            own_pid,
            own_bundle,
            hold: HOLD,
            release: RELEASE,
            holding_since: HashMap::new(),
            call: None,
        }
    }

    /// Records what the apps using the microphone are now, and returns what to do.
    pub fn update(&mut self, users: &[MicUser], now: Instant) -> Option<Action> {
        let counted: Vec<&MicUser> = users.iter().filter(|u| self.counts(u)).collect();
        self.holding_since
            .retain(|pid, _| counted.iter().any(|u| u.pid == *pid));
        for user in &counted {
            self.holding_since.entry(user.pid).or_insert(now);
        }

        if let Some(call) = &mut self.call {
            if counted.iter().any(|u| u.pid == call.pid) {
                call.released_at = None;
                return None;
            }
            let released_at = *call.released_at.get_or_insert(now);
            if now.duration_since(released_at) < self.release {
                return None;
            }
            let ended = self.call.take().and_then(|call| call.meeting);
            // An app still holding the microphone after the call ended has to
            // hold it for a full `hold` from now to start a new call.
            for since in self.holding_since.values_mut() {
                *since = now;
            }
            return ended.map(Action::Stop);
        }

        let caller = counted
            .into_iter()
            .filter(|u| now.duration_since(self.holding_since[&u.pid]) >= self.hold)
            .min_by_key(|u| self.holding_since[&u.pid])?;
        self.call = Some(Call {
            pid: caller.pid,
            meeting: None,
            released_at: None,
        });
        Some(Action::Start(caller.clone()))
    }

    /// Ties the current call to the meeting its recording started.
    pub fn started(&mut self, meeting: i64) {
        if let Some(call) = &mut self.call {
            call.meeting = Some(meeting);
        }
    }

    /// When the result of [`update`](Self::update) can next change without a
    /// change in the apps using the microphone, if ever.
    pub fn next_deadline(&self) -> Option<Instant> {
        match &self.call {
            Some(call) => call.released_at.map(|at| at + self.release),
            None => self.holding_since.values().min().map(|at| *at + self.hold),
        }
    }

    fn counts(&self, user: &MicUser) -> bool {
        user.pid != self.own_pid
            && user.bundle_id != self.own_bundle
            && !EXCLUDED_BUNDLES.contains(&user.bundle_id.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWN_PID: i32 = 1;
    const OWN_BUNDLE: &str = "com.example.notes";

    fn app(pid: i32, bundle_id: &str, name: &str) -> MicUser {
        MicUser {
            pid,
            bundle_id: bundle_id.into(),
            name: name.into(),
        }
    }

    fn zoom() -> MicUser {
        app(20, "us.zoom.xos", "Zoom")
    }

    fn browser() -> MicUser {
        app(30, "com.example.browser.helper", "Example Browser")
    }

    fn secs(s: f64) -> Duration {
        Duration::from_secs_f64(s)
    }

    /// Drives a detector with a clock that starts at zero.
    struct Clock {
        start: Instant,
        detector: Detector,
    }

    impl Clock {
        fn new() -> Self {
            Self {
                start: Instant::now(),
                detector: Detector::new(OWN_PID, OWN_BUNDLE),
            }
        }

        fn at(&mut self, seconds: f64, users: &[MicUser]) -> Option<Action> {
            self.detector.update(users, self.start + secs(seconds))
        }

        fn deadline(&self) -> Option<f64> {
            self.detector
                .next_deadline()
                .map(|at| at.duration_since(self.start).as_secs_f64())
        }

        /// Starts a Zoom call recorded as meeting 7.
        fn recording_zoom() -> Self {
            let mut clock = Self::new();
            clock.at(0.0, &[zoom()]);
            assert_eq!(clock.at(3.0, &[zoom()]), Some(Action::Start(zoom())));
            clock.detector.started(7);
            clock
        }
    }

    #[test]
    fn starts_when_an_app_holds_the_microphone_for_three_seconds() {
        let mut clock = Clock::new();
        assert_eq!(clock.at(0.0, &[zoom()]), None);
        assert_eq!(clock.deadline(), Some(3.0));
        assert_eq!(clock.at(2.9, &[zoom()]), None);
        assert_eq!(clock.at(3.0, &[zoom()]), Some(Action::Start(zoom())));
    }

    #[test]
    fn starts_for_any_app_including_a_browser() {
        let mut clock = Clock::new();
        clock.at(0.0, &[browser()]);
        assert_eq!(clock.at(3.0, &[browser()]), Some(Action::Start(browser())));
    }

    #[test]
    fn a_short_use_of_the_microphone_never_starts_a_call() {
        let mut clock = Clock::new();
        clock.at(0.0, &[zoom()]);
        assert_eq!(clock.at(2.0, &[]), None);
        assert_eq!(clock.deadline(), None);
        // Opening it again starts the hold over.
        assert_eq!(clock.at(2.5, &[zoom()]), None);
        assert_eq!(clock.at(4.0, &[zoom()]), None);
        assert_eq!(clock.at(5.5, &[zoom()]), Some(Action::Start(zoom())));
    }

    #[test]
    fn never_starts_for_earshot_itself_by_pid_or_bundle() {
        let mut clock = Clock::new();
        let by_pid = app(OWN_PID, "", "earshot");
        let by_bundle = app(40, OWN_BUNDLE, "Earshot Notes");
        clock.at(0.0, &[by_pid.clone(), by_bundle.clone()]);
        assert_eq!(clock.at(60.0, &[by_pid, by_bundle]), None);
        assert_eq!(clock.deadline(), None);
    }

    #[test]
    fn never_starts_for_system_speech_services() {
        let mut clock = Clock::new();
        let speech: Vec<MicUser> = EXCLUDED_BUNDLES
            .iter()
            .enumerate()
            .map(|(i, bundle)| app(100 + i as i32, bundle, "Speech"))
            .collect();
        clock.at(0.0, &speech);
        assert_eq!(clock.at(60.0, &speech), None);
    }

    #[test]
    fn starts_once_per_call() {
        let mut clock = Clock::recording_zoom();
        assert_eq!(clock.at(10.0, &[zoom()]), None);
        assert_eq!(clock.at(20.0, &[zoom(), browser()]), None);
    }

    #[test]
    fn the_app_that_held_the_microphone_longest_starts_the_call() {
        let mut clock = Clock::new();
        clock.at(0.0, &[zoom()]);
        clock.at(1.0, &[zoom(), browser()]);
        assert_eq!(
            clock.at(5.0, &[browser(), zoom()]),
            Some(Action::Start(zoom()))
        );
    }

    #[test]
    fn stops_five_seconds_after_the_app_releases_the_microphone() {
        let mut clock = Clock::recording_zoom();
        assert_eq!(clock.at(30.0, &[]), None);
        assert_eq!(clock.deadline(), Some(35.0));
        assert_eq!(clock.at(34.9, &[]), None);
        assert_eq!(clock.at(35.0, &[]), Some(Action::Stop(7)));
    }

    #[test]
    fn stops_after_the_app_quits_even_while_another_app_holds_the_microphone() {
        let mut clock = Clock::recording_zoom();
        assert_eq!(clock.at(30.0, &[browser()]), None);
        assert_eq!(clock.at(35.0, &[browser()]), Some(Action::Stop(7)));
        // The other app needs a full hold of its own before it starts a call.
        assert_eq!(clock.at(37.0, &[browser()]), None);
        assert_eq!(clock.at(38.0, &[browser()]), Some(Action::Start(browser())));
    }

    #[test]
    fn a_brief_release_such_as_a_microphone_switch_keeps_the_call_going() {
        let mut clock = Clock::recording_zoom();
        assert_eq!(clock.at(30.0, &[]), None);
        assert_eq!(clock.at(31.0, &[zoom()]), None);
        assert_eq!(clock.deadline(), None);
        // The next release waits a full five seconds again.
        assert_eq!(clock.at(40.0, &[]), None);
        assert_eq!(clock.at(44.0, &[]), None);
        assert_eq!(clock.at(45.0, &[]), Some(Action::Stop(7)));
    }

    #[test]
    fn a_call_that_started_no_recording_ends_without_a_stop() {
        let mut clock = Clock::new();
        clock.at(0.0, &[zoom()]);
        assert_eq!(clock.at(3.0, &[zoom()]), Some(Action::Start(zoom())));
        // No `started`: the recording didn't start, or one was already running.
        assert_eq!(clock.at(30.0, &[zoom()]), None);
        assert_eq!(clock.at(40.0, &[]), None);
        assert_eq!(clock.at(45.0, &[]), None);
        // The call is over, so the next one starts a recording again.
        clock.at(50.0, &[zoom()]);
        assert_eq!(clock.at(53.0, &[zoom()]), Some(Action::Start(zoom())));
    }
}
