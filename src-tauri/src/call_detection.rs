//! Notices calls by watching which apps use the microphone (#28). Any app
//! other than Earshot Notes that holds the microphone for [`HOLD`] counts as a
//! call; the recording it started stops [`RELEASE`] after that app quits or
//! lets go of the microphone.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use macos_audio::MicUsersWatcher;
use tauri::{AppHandle, Manager};

use crate::commands::recording;
use crate::recording::Recorder;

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

pub use macos_audio::MicUser;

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
    own_bundle: String,
    hold: Duration,
    release: Duration,
    /// When each app that might be starting a call was first seen holding the microphone.
    holding_since: HashMap<i32, Instant>,
    call: Option<Call>,
}

impl Detector {
    /// A detector that ignores this process and the app's bundle.
    pub fn new(own_pid: i32, own_bundle: impl Into<String>) -> Self {
        Self {
            own_pid,
            own_bundle: own_bundle.into(),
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

    #[cfg(test)]
    fn with_timing(mut self, hold: Duration, release: Duration) -> Self {
        self.hold = hold;
        self.release = release;
        self
    }
}

/// What the runner does with a call. A trait so tests can stand in for the app.
pub trait Calls: Send + 'static {
    /// Starts recording a new meeting with this title and returns the meeting.
    fn start(&self, title: &str) -> Result<i64, String>;
    /// Stops this meeting's recording, if it's still the active one.
    fn stop(&self, meeting_id: i64);
    /// Tells you a call in this app started a recording.
    fn notify_started(&self, app_name: &str);
}

/// Lists the apps using microphone input right now.
pub type ListMicUsers = Box<dyn Fn() -> Result<Vec<MicUser>, String> + Send>;

enum Signal {
    Changed,
    Stop,
}

/// The thread that follows calls. Dropping it stops the thread.
pub struct Runner {
    signals: Sender<Signal>,
    thread: Option<JoinHandle<()>>,
}

impl Runner {
    pub fn spawn(
        detector: Detector,
        list: ListMicUsers,
        calls: impl Calls,
    ) -> std::io::Result<Self> {
        let (signals, received) = channel();
        let thread = thread::Builder::new()
            .name("call-detection".into())
            .spawn(move || run(detector, list, calls, received))?;
        Ok(Self {
            signals,
            thread: Some(thread),
        })
    }

    /// A function to call whenever the apps using the microphone may have
    /// changed. It never blocks.
    pub fn on_change(&self) -> impl Fn() + Send + Sync + 'static {
        let signals = self.signals.clone();
        move || {
            // Fails only once the runner stopped, when changes no longer matter.
            let _ = signals.send(Signal::Changed);
        }
    }
}

impl Drop for Runner {
    fn drop(&mut self) {
        let _ = self.signals.send(Signal::Stop);
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            log::error!("the call detection thread panicked");
        }
    }
}

fn run(mut detector: Detector, list: ListMicUsers, calls: impl Calls, signals: Receiver<Signal>) {
    loop {
        match list() {
            Ok(users) => act(&mut detector, &users, &calls),
            Err(error) => log::warn!("couldn't list the apps using the microphone: {error}"),
        }
        let wait = detector
            .next_deadline()
            .map(|at| at.saturating_duration_since(Instant::now()));
        let signal = match wait {
            Some(wait) => match signals.recv_timeout(wait) {
                Ok(signal) => signal,
                Err(RecvTimeoutError::Timeout) => Signal::Changed,
                Err(RecvTimeoutError::Disconnected) => Signal::Stop,
            },
            None => signals.recv().unwrap_or(Signal::Stop),
        };
        // One fresh list covers every change already waiting.
        if matches!(signal, Signal::Stop) || signals.try_iter().any(|s| matches!(s, Signal::Stop)) {
            return;
        }
    }
}

fn act(detector: &mut Detector, users: &[MicUser], calls: &impl Calls) {
    match detector.update(users, Instant::now()) {
        Some(Action::Start(user)) => match calls.start(&title(&user.name)) {
            Ok(meeting_id) => {
                log::info!(
                    "a call in {} started recording meeting {meeting_id}",
                    user.name
                );
                detector.started(meeting_id);
                calls.notify_started(&user.name);
            }
            Err(error) => log::info!("a call in {} wasn't recorded: {error}", user.name),
        },
        Some(Action::Stop(meeting_id)) => {
            log::info!("the call recorded in meeting {meeting_id} ended");
            calls.stop(meeting_id);
        }
        None => {}
    }
}

/// The title and body of the notification that a call in this app started a
/// recording.
pub fn started_notification(app_name: &str) -> (String, String) {
    let (heading, user) = match app_name.trim() {
        "" => ("Recording a call".to_owned(), "An app"),
        name => (format!("Recording {name} call"), name),
    };
    (
        heading,
        format!(
            "{user} is using the microphone. To stop recording, use the Earshot Notes menu bar icon."
        ),
    )
}

/// The title of a meeting a call in this app started, such as "Zoom call".
pub fn title(app_name: &str) -> String {
    if app_name.trim().is_empty() {
        "Call".into()
    } else {
        format!("{} call", app_name.trim())
    }
}

/// Whether calls are being watched. Holds whatever keeps the watch running,
/// and dropping that stops it.
#[derive(Default)]
pub struct CallWatch(Mutex<Option<Box<dyn Send>>>);

impl CallWatch {
    /// Starts or stops watching for calls. `start` runs only when turning on
    /// a watch that isn't running; if it fails, the watch stays off.
    pub fn set(
        &self,
        on: bool,
        start: impl FnOnce() -> Result<Box<dyn Send>, String>,
    ) -> Result<(), String> {
        let mut running = self.0.lock().unwrap_or_else(|e| e.into_inner());
        match (on, running.is_some()) {
            (true, false) => *running = Some(start()?),
            // Stopping joins the runner, which may be stopping a recording.
            (false, true) => drop(running.take()),
            _ => {}
        }
        Ok(())
    }

    /// Stops watching, if it is.
    pub fn stop(&self) {
        let _ = self.set(false, || Err(String::new()));
    }
}

/// Starts watching for calls in other apps: the Core Audio watcher signals the
/// runner, and the runner records calls through the app.
pub fn watch(app: &AppHandle) -> Result<Box<dyn Send>, String> {
    // Field order matters: the watcher stops before the runner it signals.
    struct Watching {
        _watcher: MicUsersWatcher,
        _runner: Runner,
    }
    let detector = Detector::new(std::process::id() as i32, app.config().identifier.clone());
    let runner = Runner::spawn(
        detector,
        Box::new(macos_audio::mic_users),
        AppCalls(app.clone()),
    )
    .map_err(|e| e.to_string())?;
    let watcher = MicUsersWatcher::start(runner.on_change())?;
    macos_audio::request_notifications();
    Ok(Box::new(Watching {
        _watcher: watcher,
        _runner: runner,
    }))
}

/// Records calls through the same paths as the menu bar.
struct AppCalls(AppHandle);

impl Calls for AppCalls {
    fn start(&self, title: &str) -> Result<i64, String> {
        // Checked first so a call during a recording doesn't create and delete a meeting.
        if let Some(meeting_id) = self.0.state::<Arc<Recorder>>().active_meeting() {
            return Err(format!("meeting {meeting_id} is already recording"));
        }
        recording::record_new_meeting(&self.0, title)
    }

    fn stop(&self, meeting_id: i64) {
        if let Err(error) = recording::stop_meeting(&self.0, meeting_id) {
            log::error!(
                "couldn't stop recording meeting {meeting_id} after its call ended: {}",
                error.message
            );
        }
    }

    fn notify_started(&self, app_name: &str) {
        let (title, body) = started_notification(app_name);
        if !macos_audio::notify(&title, &body) {
            log::info!("notifications aren't available, so the call's recording started silently");
        }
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
        // In either order the list reports them.
        for later in [vec![browser(), zoom()], vec![zoom(), browser()]] {
            let mut clock = Clock::new();
            clock.at(0.0, &[zoom()]);
            clock.at(1.0, &later);
            assert_eq!(clock.at(5.0, &later), Some(Action::Start(zoom())));
        }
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

    #[test]
    fn titles_a_meeting_after_the_app() {
        assert_eq!(title("Zoom"), "Zoom call");
        assert_eq!(title(" Google Chrome "), "Google Chrome call");
        assert_eq!(title(""), "Call");
    }

    #[test]
    fn the_notification_names_the_call_and_how_to_stop_it() {
        assert_eq!(
            started_notification("Zoom"),
            (
                "Recording Zoom call".into(),
                "Zoom is using the microphone. To stop recording, use the Earshot Notes menu bar icon."
                    .into()
            )
        );
        let (title, body) = started_notification("");
        assert_eq!(title, "Recording a call");
        assert!(body.starts_with("An app is using the microphone."));
    }

    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    /// Flags when the watch it stands in for stops.
    struct FakeWatch(Arc<AtomicBool>);

    impl Drop for FakeWatch {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    #[test]
    fn the_call_watch_starts_once_when_turned_on_and_stops_when_turned_off() {
        let watch = CallWatch::default();
        let starts = AtomicUsize::new(0);
        let stopped = Arc::new(AtomicBool::new(false));
        let start = || {
            starts.fetch_add(1, Ordering::SeqCst);
            Ok(Box::new(FakeWatch(Arc::clone(&stopped))) as Box<dyn Send>)
        };

        watch.set(false, start).unwrap();
        assert_eq!(starts.load(Ordering::SeqCst), 0);

        watch.set(true, start).unwrap();
        watch.set(true, start).unwrap();
        assert_eq!(starts.load(Ordering::SeqCst), 1);
        assert!(!stopped.load(Ordering::SeqCst));

        watch.set(false, start).unwrap();
        assert!(stopped.load(Ordering::SeqCst));
    }

    #[test]
    fn the_call_watch_stays_off_when_it_cannot_start() {
        let watch = CallWatch::default();
        assert_eq!(
            watch.set(true, || Err("no Core Audio".into())),
            Err("no Core Audio".into())
        );
        let started = AtomicBool::new(false);
        watch
            .set(true, || {
                started.store(true, Ordering::SeqCst);
                Ok(Box::new(()) as Box<dyn Send>)
            })
            .unwrap();
        assert!(started.load(Ordering::SeqCst));
    }

    /// A stand-in for the app that records what the runner asked of it.
    #[derive(Clone, Default)]
    struct FakeCalls {
        events: Arc<Mutex<Vec<String>>>,
        refuse: bool,
    }

    impl FakeCalls {
        fn events(&self) -> Vec<String> {
            self.events.lock().unwrap().clone()
        }

        /// Waits up to two seconds for the events to reach `expected`.
        fn wait_for(&self, expected: &[&str]) {
            let deadline = Instant::now() + Duration::from_secs(2);
            while self.events() != expected && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(5));
            }
            assert_eq!(self.events(), expected);
        }
    }

    impl Calls for FakeCalls {
        fn start(&self, title: &str) -> Result<i64, String> {
            self.events.lock().unwrap().push(format!("start {title}"));
            if self.refuse {
                Err("already recording".into())
            } else {
                Ok(7)
            }
        }

        fn stop(&self, meeting_id: i64) {
            self.events
                .lock()
                .unwrap()
                .push(format!("stop {meeting_id}"));
        }

        fn notify_started(&self, app_name: &str) {
            self.events
                .lock()
                .unwrap()
                .push(format!("notify {app_name}"));
        }
    }

    /// A fake list of the apps using the microphone, and a runner reading it.
    fn spawn_runner(calls: &FakeCalls) -> (Arc<Mutex<Vec<MicUser>>>, Runner) {
        let users = Arc::new(Mutex::new(Vec::new()));
        let listed = Arc::clone(&users);
        let detector = Detector::new(OWN_PID, OWN_BUNDLE).with_timing(secs(0.03), secs(0.06));
        let runner = Runner::spawn(
            detector,
            Box::new(move || Ok(listed.lock().unwrap().clone())),
            calls.clone(),
        )
        .unwrap();
        (users, runner)
    }

    #[test]
    fn the_runner_records_notifies_and_stops_a_call() {
        let calls = FakeCalls::default();
        let (users, runner) = spawn_runner(&calls);
        let changed = runner.on_change();

        *users.lock().unwrap() = vec![zoom()];
        changed();
        calls.wait_for(&["start Zoom call", "notify Zoom"]);

        users.lock().unwrap().clear();
        changed();
        calls.wait_for(&["start Zoom call", "notify Zoom", "stop 7"]);
    }

    #[test]
    fn the_runner_neither_notifies_nor_stops_a_call_it_could_not_record() {
        let calls = FakeCalls {
            refuse: true,
            ..FakeCalls::default()
        };
        let (users, runner) = spawn_runner(&calls);
        let changed = runner.on_change();

        *users.lock().unwrap() = vec![zoom()];
        changed();
        calls.wait_for(&["start Zoom call"]);
        users.lock().unwrap().clear();
        changed();
        thread::sleep(Duration::from_millis(150));
        assert_eq!(calls.events(), ["start Zoom call"]);
    }

    #[test]
    fn dropping_the_runner_stops_it_while_it_waits_on_a_deadline() {
        let calls = FakeCalls::default();
        let (users, runner) = spawn_runner(&calls);
        *users.lock().unwrap() = vec![zoom()];
        runner.on_change()();
        drop(runner);
        thread::sleep(Duration::from_millis(100));
        assert!(calls.events().is_empty());
    }
}
