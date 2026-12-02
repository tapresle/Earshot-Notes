//! Notices calls by watching which apps use the microphone (#28). Any app
//! other than Earshot Notes that holds the microphone for [`HOLD`] counts as a
//! call; the recording it started stops [`RELEASE`] after that app quits or
//! lets go of the microphone. A call either starts recording right away, or
//! asks first and records only if you choose **Record** within [`ASK_FOR`] (#207).

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use macos_audio::{MicUsersWatcher, NotificationAnswers};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::commands::recording;
use crate::recording::Recorder;
use crate::store::Store;
use crate::store::settings::CALL_START;

/// How long an app must hold the microphone before it counts as a call, so
/// Siri, dictation, and voice search, which open it briefly, never do.
pub const HOLD: Duration = Duration::from_secs(3);
/// How long after the calling app lets go of the microphone the recording
/// stops, so a brief release, such as a switch to another microphone, doesn't
/// end it.
pub const RELEASE: Duration = Duration::from_secs(5);
/// How long the question whether to record a call waits for an answer. With no
/// answer by then, the call isn't recorded.
pub const ASK_FOR: Duration = Duration::from_secs(15);

/// What a call does when it starts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CallStart {
    /// Asks with a notification, and records only if you choose **Record**.
    #[default]
    Ask,
    /// Records right away, and a notification says so.
    Record,
}

impl CallStart {
    /// Reads a stored value. A missing or unknown value is `Ask`.
    pub fn from_setting(value: Option<&str>) -> Self {
        match value {
            Some("record") => CallStart::Record,
            _ => CallStart::Ask,
        }
    }

    /// The value stored for this choice.
    pub fn as_setting(self) -> &'static str {
        match self {
            CallStart::Ask => "ask",
            CallStart::Record => "record",
        }
    }
}

/// System services that hold the microphone without being a call: speech
/// services, and the screen capture service, which opens it alongside a
/// calling app such as Slack.
const EXCLUDED_BUNDLES: &[&str] = &[
    "com.apple.assistantd",
    "com.apple.Siri",
    "com.apple.corespeechd",
    "com.apple.SpeechRecognitionCore.speechrecognitiond",
    "com.apple.SpeechRecognitionCore.brokerd",
    "com.apple.replayd",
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

    /// Whether a call is going on, recorded or not.
    pub fn in_call(&self) -> bool {
        self.call.is_some()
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
    /// Starts recording a new untitled meeting and returns the meeting.
    fn start(&self) -> Result<i64, String>;
    /// Stops this meeting's recording, if it's still the active one.
    fn stop(&self, meeting_id: i64);
    /// Tells you a call in this app started a recording.
    fn notify_started(&self, app_name: &str);
    /// What a call does when it starts, read as each call starts.
    fn call_start(&self) -> CallStart;
    /// Asks whether to record a call in this app, under this question id.
    /// Returns false when it couldn't ask.
    fn ask(&self, id: &str, app_name: &str) -> bool;
    /// Takes back the question with this id.
    fn withdraw(&self, id: &str);
}

/// A question about recording a call that hasn't been answered yet.
struct Asking {
    id: String,
    app_name: String,
    until: Instant,
}

/// Follows calls: turns the detector's actions into recordings or questions,
/// and questions' answers into recordings. Time is passed in.
pub struct Follow {
    detector: Detector,
    ask_for: Duration,
    asking: Option<Asking>,
    ids: String,
    asked: u64,
    /// The apps last seen using the microphone, by pid, to log only changes.
    seen: Vec<MicUser>,
}

impl Follow {
    /// Questions are identified as `{ids}-1`, `{ids}-2`, and so on. Pass an
    /// `ids` prefix that no earlier watch used, so a question never reuses
    /// the identifier of one macOS still shows or remembers.
    pub fn new(detector: Detector, ids: impl Into<String>) -> Self {
        Self {
            detector,
            ids: ids.into(),
            ask_for: ASK_FOR,
            asking: None,
            asked: 0,
            seen: Vec::new(),
        }
    }

    /// Acts on what the apps using the microphone are now.
    pub fn update(&mut self, users: &[MicUser], now: Instant, calls: &impl Calls) {
        if let Some(change) = self.note(users) {
            log::info!("apps using the microphone: {change}");
        }
        match self.detector.update(users, now) {
            Some(Action::Start(user)) => match calls.call_start() {
                CallStart::Record => self.record(&user.name, calls, true),
                CallStart::Ask => self.ask(&user.name, now, calls),
            },
            Some(Action::Stop(meeting_id)) => {
                log::info!("the call recorded in meeting {meeting_id} ended");
                calls.stop(meeting_id);
            }
            None => {}
        }
        if !self.detector.in_call() {
            self.withdraw(calls, "the call ended");
        }
    }

    /// Remembers the apps using the microphone, and describes them when they
    /// differ from the last ones seen, in any order. Each is shown with its pid,
    /// bundle id, and name, and marked when it can't start a call.
    fn note(&mut self, users: &[MicUser]) -> Option<String> {
        let mut sorted = users.to_vec();
        sorted.sort_by_key(|user| user.pid);
        if sorted == self.seen {
            return None;
        }
        self.seen = sorted;
        if self.seen.is_empty() {
            return Some("none".into());
        }
        let described: Vec<String> = self
            .seen
            .iter()
            .map(|user| {
                let ignored = if self.detector.counts(user) {
                    ""
                } else {
                    ", ignored"
                };
                format!(
                    "{} ({}, pid {}{ignored})",
                    user.name, user.bundle_id, user.pid
                )
            })
            .collect();
        Some(described.join("; "))
    }

    /// Acts on an answer to the question with this id: records the call for
    /// **Record**, as long as the question is still open.
    pub fn answer(&mut self, id: &str, record: bool, now: Instant, calls: &impl Calls) {
        self.expire(now, calls);
        let Some(asking) = self.asking.take_if(|asking| asking.id == id) else {
            log::info!("ignored an answer to question {id}, which is no longer open");
            return;
        };
        if record {
            self.record(&asking.app_name, calls, false);
        } else {
            log::info!("you chose not to record the call in {}", asking.app_name);
        }
    }

    /// Takes back a question that has waited [`ASK_FOR`] without an answer.
    pub fn expire(&mut self, now: Instant, calls: &impl Calls) {
        if self
            .asking
            .as_ref()
            .is_some_and(|asking| now >= asking.until)
        {
            self.withdraw(calls, "no one answered in time");
        }
    }

    /// Takes back an open question, since following calls stopped.
    pub fn finish(&mut self, calls: &impl Calls) {
        self.withdraw(calls, "calls are no longer watched");
    }

    /// When something can next change without a change in the apps using the
    /// microphone or an answer, if ever.
    pub fn next_deadline(&self) -> Option<Instant> {
        let until = self.asking.as_ref().map(|asking| asking.until);
        match (self.detector.next_deadline(), until) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    fn record(&mut self, app_name: &str, calls: &impl Calls, notify: bool) {
        match calls.start() {
            Ok(meeting_id) => {
                log::info!("a call in {app_name} started recording meeting {meeting_id}");
                self.detector.started(meeting_id);
                if notify {
                    calls.notify_started(app_name);
                }
            }
            Err(error) => log::info!("a call in {app_name} wasn't recorded: {error}"),
        }
    }

    fn ask(&mut self, app_name: &str, now: Instant, calls: &impl Calls) {
        self.asked += 1;
        let id = format!("{}-{}", self.ids, self.asked);
        log::info!("asking whether to record the call in {app_name} as {id}");
        if !calls.ask(&id, app_name) {
            log::info!(
                "couldn't ask whether to record the call in {app_name}, so it isn't recorded"
            );
            return;
        }
        self.asking = Some(Asking {
            id,
            app_name: app_name.to_owned(),
            until: now + self.ask_for,
        });
    }

    fn withdraw(&mut self, calls: &impl Calls, why: &str) {
        if let Some(asking) = self.asking.take() {
            log::info!(
                "took back the question whether to record the call in {}: {why}",
                asking.app_name
            );
            calls.withdraw(&asking.id);
        }
    }

    #[cfg(test)]
    fn with_ask_for(mut self, ask_for: Duration) -> Self {
        self.ask_for = ask_for;
        self
    }
}

/// Lists the apps using microphone input right now.
pub type ListMicUsers = Box<dyn Fn() -> Result<Vec<MicUser>, String> + Send>;

enum Signal {
    Changed,
    Answer { id: String, record: bool },
    Stop,
}

/// The thread that follows calls. Dropping it stops the thread.
pub struct Runner {
    signals: Sender<Signal>,
    thread: Option<JoinHandle<()>>,
}

impl Runner {
    pub fn spawn(follow: Follow, list: ListMicUsers, calls: impl Calls) -> std::io::Result<Self> {
        let (signals, received) = channel();
        let thread = thread::Builder::new()
            .name("call-detection".into())
            .spawn(move || run(follow, list, calls, received))?;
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

    /// A function to call with each answer to a question: its id, and true
    /// for **Record**. It never blocks.
    pub fn on_answer(&self) -> impl Fn(&str, bool) + Send + Sync + 'static {
        let signals = self.signals.clone();
        move |id, record| {
            // Fails only once the runner stopped, when answers no longer matter.
            let _ = signals.send(Signal::Answer {
                id: id.to_owned(),
                record,
            });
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

fn run(mut follow: Follow, list: ListMicUsers, calls: impl Calls, signals: Receiver<Signal>) {
    loop {
        match list() {
            Ok(users) => follow.update(&users, Instant::now(), &calls),
            Err(error) => log::warn!("couldn't list the apps using the microphone: {error}"),
        }
        // Answers need no fresh list, so wait on until a change or a deadline.
        loop {
            follow.expire(Instant::now(), &calls);
            let wait = follow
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
            match signal {
                Signal::Changed => break,
                Signal::Answer { id, record } => follow.answer(&id, record, Instant::now(), &calls),
                Signal::Stop => return follow.finish(&calls),
            }
        }
        // One fresh list covers every change already waiting.
        for signal in signals.try_iter() {
            match signal {
                Signal::Changed => {}
                Signal::Answer { id, record } => follow.answer(&id, record, Instant::now(), &calls),
                Signal::Stop => return follow.finish(&calls),
            }
        }
    }
}

/// The title and body of the question whether to record a call in this app.
pub fn ask_notification(app_name: &str) -> (String, String) {
    let (heading, user) = match app_name.trim() {
        "" => ("Record this call?".to_owned(), "An app"),
        name => (format!("Record this {name} call?"), name),
    };
    (
        heading,
        format!(
            "{user} is using the microphone. Earshot Notes records only if you choose Record within {} seconds.",
            ASK_FOR.as_secs()
        ),
    )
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
    // Field order matters: the watcher and answers stop before the runner they signal.
    struct Watching {
        _watcher: MicUsersWatcher,
        _answers: NotificationAnswers,
        _runner: Runner,
    }
    let detector = Detector::new(std::process::id() as i32, app.config().identifier.clone());
    // Unique across launches and watches, so macOS never sees an identifier twice.
    let started = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let runner = Runner::spawn(
        Follow::new(detector, format!("earshot-call-{started}")),
        Box::new(macos_audio::mic_users),
        AppCalls(app.clone()),
    )
    .map_err(|e| e.to_string())?;
    let watcher = MicUsersWatcher::start(runner.on_change())?;
    let answers = NotificationAnswers::start(runner.on_answer());
    macos_audio::request_notifications();
    Ok(Box::new(Watching {
        _watcher: watcher,
        _answers: answers,
        _runner: runner,
    }))
}

/// Records calls through the same paths as the menu bar.
struct AppCalls(AppHandle);

impl Calls for AppCalls {
    fn start(&self) -> Result<i64, String> {
        // Checked first so a call during a recording doesn't create and delete a meeting.
        if let Some(meeting_id) = self.0.state::<Arc<Recorder>>().active_meeting() {
            return Err(format!("meeting {meeting_id} is already recording"));
        }
        // Untitled, like a meeting started from the menu bar, so summarizing names it.
        recording::record_new_meeting(&self.0, "")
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
        if let Err(error) = macos_audio::notify(&title, &body) {
            log::warn!("the call's recording started without a notification: {error}");
        }
    }

    fn call_start(&self) -> CallStart {
        match self.0.state::<Arc<Store>>().setting(CALL_START) {
            Ok(value) => CallStart::from_setting(value.as_deref()),
            Err(error) => {
                log::warn!("couldn't read what a call does when it starts, so it asks: {error}");
                CallStart::Ask
            }
        }
    }

    fn ask(&self, id: &str, app_name: &str) -> bool {
        let settings =
            macos_audio::notification_settings().unwrap_or_else(|| "macOS didn't say".to_owned());
        log::info!("notification settings when asking {id}: {settings}");
        let (title, body) = ask_notification(app_name);
        match macos_audio::ask(id, &title, &body) {
            Ok(()) => true,
            Err(error) => {
                log::warn!("couldn't ask {id}: {error}");
                false
            }
        }
    }

    fn withdraw(&self, id: &str) {
        macos_audio::remove_notification(id);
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
    fn a_slack_huddle_is_slack_s_call_not_the_screen_capture_service_s() {
        // A huddle opens the microphone in Slack's helper and in replayd at the
        // same moment, and Core Audio may list either first.
        let slack = app(13040, "com.tinyspeck.slackmacgap.helper", "Slack");
        let replayd = app(77527, "com.apple.replayd", "replayd");
        for both in [
            vec![replayd.clone(), slack.clone()],
            vec![slack.clone(), replayd.clone()],
        ] {
            let mut clock = Clock::new();
            clock.at(0.0, &both);
            assert_eq!(clock.at(3.0, &both), Some(Action::Start(slack.clone())));
        }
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
        cannot_ask: bool,
        start_as: Arc<Mutex<CallStart>>,
    }

    impl FakeCalls {
        fn starting_as(start_as: CallStart) -> Self {
            Self {
                start_as: Arc::new(Mutex::new(start_as)),
                ..Self::default()
            }
        }

        fn push(&self, event: String) {
            self.events.lock().unwrap().push(event);
        }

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
        fn start(&self) -> Result<i64, String> {
            self.push("start".into());
            if self.refuse {
                Err("already recording".into())
            } else {
                Ok(7)
            }
        }

        fn stop(&self, meeting_id: i64) {
            self.push(format!("stop {meeting_id}"));
        }

        fn notify_started(&self, app_name: &str) {
            self.push(format!("notify {app_name}"));
        }

        fn call_start(&self) -> CallStart {
            *self.start_as.lock().unwrap()
        }

        fn ask(&self, id: &str, app_name: &str) -> bool {
            self.push(format!("ask {id} {app_name}"));
            !self.cannot_ask
        }

        fn withdraw(&self, id: &str) {
            self.push(format!("withdraw {id}"));
        }
    }

    /// Drives a `Follow` with a clock that starts at zero.
    struct Script {
        start: Instant,
        follow: Follow,
        calls: FakeCalls,
    }

    impl Script {
        fn new(calls: FakeCalls) -> Self {
            Self {
                start: Instant::now(),
                follow: Follow::new(Detector::new(OWN_PID, OWN_BUNDLE), "earshot-call"),
                calls,
            }
        }

        fn asking() -> Self {
            Self::new(FakeCalls::starting_as(CallStart::Ask))
        }

        fn at(&mut self, seconds: f64, users: &[MicUser]) {
            self.follow
                .update(users, self.start + secs(seconds), &self.calls);
        }

        fn answer(&mut self, seconds: f64, id: &str, record: bool) {
            self.follow
                .answer(id, record, self.start + secs(seconds), &self.calls);
        }

        fn expire(&mut self, seconds: f64) {
            self.follow.expire(self.start + secs(seconds), &self.calls);
        }

        fn deadline(&self) -> Option<f64> {
            self.follow
                .next_deadline()
                .map(|at| at.duration_since(self.start).as_secs_f64())
        }

        /// A Zoom call that started at zero and was asked about at 3 seconds.
        fn asked_about_zoom() -> Self {
            let mut script = Self::asking();
            script.at(0.0, &[zoom()]);
            script.at(3.0, &[zoom()]);
            assert_eq!(script.calls.events(), ["ask earshot-call-1 Zoom"]);
            script
        }
    }

    #[test]
    fn call_start_defaults_to_asking_and_reads_its_stored_values() {
        assert_eq!(CallStart::default(), CallStart::Ask);
        assert_eq!(CallStart::from_setting(None), CallStart::Ask);
        assert_eq!(CallStart::from_setting(Some("bogus")), CallStart::Ask);
        for start in [CallStart::Ask, CallStart::Record] {
            assert_eq!(CallStart::from_setting(Some(start.as_setting())), start);
        }
    }

    #[test]
    fn records_right_away_when_set_to_record() {
        let mut script = Script::new(FakeCalls::starting_as(CallStart::Record));
        script.at(0.0, &[zoom()]);
        script.at(3.0, &[zoom()]);
        assert_eq!(script.calls.events(), ["start", "notify Zoom"]);
    }

    #[test]
    fn asks_instead_of_recording_and_records_only_on_record() {
        let mut script = Script::asked_about_zoom();
        script.at(10.0, &[zoom()]);
        assert_eq!(script.calls.events(), ["ask earshot-call-1 Zoom"]);

        script.answer(12.0, "earshot-call-1", true);
        assert_eq!(script.calls.events(), ["ask earshot-call-1 Zoom", "start"]);

        // The recording stops with the call, the same as one started right away.
        script.at(30.0, &[]);
        script.at(35.0, &[]);
        assert_eq!(
            script.calls.events(),
            ["ask earshot-call-1 Zoom", "start", "stop 7"]
        );
    }

    #[test]
    fn not_now_records_nothing_and_does_not_ask_again_for_that_call() {
        let mut script = Script::asked_about_zoom();
        script.answer(5.0, "earshot-call-1", false);
        script.at(30.0, &[zoom()]);
        script.at(40.0, &[]);
        script.at(45.0, &[]);
        assert_eq!(script.calls.events(), ["ask earshot-call-1 Zoom"]);
        // A second answer to the same question does nothing.
        script.answer(46.0, "earshot-call-1", true);
        assert_eq!(script.calls.events(), ["ask earshot-call-1 Zoom"]);
    }

    #[test]
    fn takes_back_a_question_unanswered_after_fifteen_seconds_and_records_nothing() {
        let mut script = Script::asked_about_zoom();
        assert_eq!(script.deadline(), Some(18.0));
        script.expire(17.9);
        assert_eq!(script.calls.events(), ["ask earshot-call-1 Zoom"]);
        script.expire(18.0);
        assert_eq!(
            script.calls.events(),
            ["ask earshot-call-1 Zoom", "withdraw earshot-call-1"]
        );
        assert_eq!(script.deadline(), None);

        // Record after the time ran out records nothing, and the call isn't asked about again.
        script.answer(19.0, "earshot-call-1", true);
        script.at(30.0, &[zoom()]);
        assert_eq!(
            script.calls.events(),
            ["ask earshot-call-1 Zoom", "withdraw earshot-call-1"]
        );
    }

    #[test]
    fn record_arriving_after_fifteen_seconds_records_nothing_even_before_the_timer_ran() {
        let mut script = Script::asked_about_zoom();
        script.answer(18.0, "earshot-call-1", true);
        assert_eq!(
            script.calls.events(),
            ["ask earshot-call-1 Zoom", "withdraw earshot-call-1"]
        );
    }

    #[test]
    fn a_call_that_ends_before_an_answer_takes_its_question_back() {
        let mut script = Script::asked_about_zoom();
        script.at(5.0, &[]);
        assert_eq!(script.deadline(), Some(10.0));
        script.at(10.0, &[]);
        assert_eq!(
            script.calls.events(),
            ["ask earshot-call-1 Zoom", "withdraw earshot-call-1"]
        );
        script.answer(11.0, "earshot-call-1", true);
        assert_eq!(script.calls.events().len(), 2);
    }

    #[test]
    fn an_answer_to_an_earlier_call_does_not_record_the_current_one() {
        let mut script = Script::asked_about_zoom();
        script.at(5.0, &[]);
        script.at(10.0, &[]);
        script.at(20.0, &[browser()]);
        script.at(23.0, &[browser()]);
        script.answer(24.0, "earshot-call-1", true);
        assert_eq!(
            script.calls.events(),
            [
                "ask earshot-call-1 Zoom",
                "withdraw earshot-call-1",
                "ask earshot-call-2 Example Browser",
            ]
        );
        script.answer(25.0, "earshot-call-2", true);
        assert_eq!(script.calls.events().last().unwrap(), "start");
    }

    #[test]
    fn a_call_it_could_not_ask_about_is_neither_recorded_nor_asked_about_again() {
        let mut script = Script::new(FakeCalls {
            cannot_ask: true,
            ..FakeCalls::starting_as(CallStart::Ask)
        });
        script.at(0.0, &[zoom()]);
        script.at(3.0, &[zoom()]);
        script.at(30.0, &[zoom()]);
        assert_eq!(script.calls.events(), ["ask earshot-call-1 Zoom"]);
        assert_eq!(script.deadline(), None);
    }

    #[test]
    fn each_call_reads_what_to_do_as_it_starts() {
        let calls = FakeCalls::starting_as(CallStart::Record);
        let mut script = Script::new(calls.clone());
        script.at(0.0, &[zoom()]);
        script.at(3.0, &[zoom()]);
        script.at(10.0, &[]);
        script.at(15.0, &[]);
        *calls.start_as.lock().unwrap() = CallStart::Ask;
        script.at(20.0, &[zoom()]);
        script.at(23.0, &[zoom()]);
        assert_eq!(
            calls.events(),
            ["start", "notify Zoom", "stop 7", "ask earshot-call-1 Zoom"]
        );
    }

    #[test]
    fn numbers_questions_under_the_prefix_it_was_given() {
        let calls = FakeCalls::starting_as(CallStart::Ask);
        let mut follow = Follow::new(
            Detector::new(OWN_PID, OWN_BUNDLE),
            "earshot-call-1764700000000",
        );
        let start = Instant::now();
        follow.update(&[zoom()], start, &calls);
        follow.update(&[zoom()], start + secs(3.0), &calls);
        assert_eq!(calls.events(), ["ask earshot-call-1764700000000-1 Zoom"]);
    }

    #[test]
    fn describes_the_apps_using_the_microphone_only_when_they_change() {
        let mut follow = Follow::new(Detector::new(OWN_PID, OWN_BUNDLE), "earshot-call");
        let speech = app(50, "com.apple.corespeechd", "corespeechd");
        assert_eq!(follow.note(&[]), None);
        assert_eq!(
            follow.note(&[zoom(), speech.clone()]).as_deref(),
            Some(
                "Zoom (us.zoom.xos, pid 20); corespeechd (com.apple.corespeechd, pid 50, ignored)"
            )
        );
        // The same apps in another order are no change.
        assert_eq!(follow.note(&[speech, zoom()]), None);
        assert_eq!(follow.note(&[]).as_deref(), Some("none"));
    }

    #[test]
    fn finishing_takes_back_an_open_question() {
        let mut script = Script::asked_about_zoom();
        script.follow.finish(&script.calls);
        assert_eq!(
            script.calls.events(),
            ["ask earshot-call-1 Zoom", "withdraw earshot-call-1"]
        );
    }

    #[test]
    fn the_question_names_the_app_and_the_time_to_answer() {
        assert_eq!(
            ask_notification("Zoom"),
            (
                "Record this Zoom call?".into(),
                "Zoom is using the microphone. Earshot Notes records only if you choose Record within 15 seconds."
                    .into()
            )
        );
        let (title, body) = ask_notification(" ");
        assert_eq!(title, "Record this call?");
        assert!(body.starts_with("An app is using the microphone."));
    }

    /// A fake list of the apps using the microphone, and a runner reading it.
    fn spawn_runner(calls: &FakeCalls, ask_for: f64) -> (Arc<Mutex<Vec<MicUser>>>, Runner) {
        let users = Arc::new(Mutex::new(Vec::new()));
        let listed = Arc::clone(&users);
        let detector = Detector::new(OWN_PID, OWN_BUNDLE).with_timing(secs(0.03), secs(0.06));
        let runner = Runner::spawn(
            Follow::new(detector, "earshot-call").with_ask_for(secs(ask_for)),
            Box::new(move || Ok(listed.lock().unwrap().clone())),
            calls.clone(),
        )
        .unwrap();
        (users, runner)
    }

    #[test]
    fn the_runner_asks_and_records_when_you_choose_record() {
        let calls = FakeCalls::starting_as(CallStart::Ask);
        let (users, runner) = spawn_runner(&calls, 60.0);
        *users.lock().unwrap() = vec![zoom()];
        runner.on_change()();
        calls.wait_for(&["ask earshot-call-1 Zoom"]);

        runner.on_answer()("earshot-call-1", true);
        calls.wait_for(&["ask earshot-call-1 Zoom", "start"]);

        users.lock().unwrap().clear();
        runner.on_change()();
        calls.wait_for(&["ask earshot-call-1 Zoom", "start", "stop 7"]);
    }

    #[test]
    fn the_runner_takes_back_an_unanswered_question_on_its_own() {
        let calls = FakeCalls::starting_as(CallStart::Ask);
        let (users, runner) = spawn_runner(&calls, 0.1);
        *users.lock().unwrap() = vec![zoom()];
        runner.on_change()();
        calls.wait_for(&["ask earshot-call-1 Zoom", "withdraw earshot-call-1"]);
    }

    #[test]
    fn stopping_the_runner_takes_back_an_open_question() {
        let calls = FakeCalls::starting_as(CallStart::Ask);
        let (users, runner) = spawn_runner(&calls, 60.0);
        *users.lock().unwrap() = vec![zoom()];
        runner.on_change()();
        calls.wait_for(&["ask earshot-call-1 Zoom"]);
        drop(runner);
        assert_eq!(
            calls.events(),
            ["ask earshot-call-1 Zoom", "withdraw earshot-call-1"]
        );
    }

    #[test]
    fn the_runner_records_notifies_and_stops_a_call() {
        let calls = FakeCalls::starting_as(CallStart::Record);
        let (users, runner) = spawn_runner(&calls, 0.1);
        let changed = runner.on_change();

        *users.lock().unwrap() = vec![zoom()];
        changed();
        calls.wait_for(&["start", "notify Zoom"]);

        users.lock().unwrap().clear();
        changed();
        calls.wait_for(&["start", "notify Zoom", "stop 7"]);
    }

    #[test]
    fn the_runner_neither_notifies_nor_stops_a_call_it_could_not_record() {
        let calls = FakeCalls {
            refuse: true,
            ..FakeCalls::starting_as(CallStart::Record)
        };
        let (users, runner) = spawn_runner(&calls, 0.1);
        let changed = runner.on_change();

        *users.lock().unwrap() = vec![zoom()];
        changed();
        calls.wait_for(&["start"]);
        users.lock().unwrap().clear();
        changed();
        thread::sleep(Duration::from_millis(150));
        assert_eq!(calls.events(), ["start"]);
    }

    #[test]
    fn dropping_the_runner_stops_it_while_it_waits_on_a_deadline() {
        let calls = FakeCalls::starting_as(CallStart::Record);
        let (users, runner) = spawn_runner(&calls, 0.1);
        *users.lock().unwrap() = vec![zoom()];
        runner.on_change()();
        drop(runner);
        thread::sleep(Duration::from_millis(100));
        assert!(calls.events().is_empty());
    }
}
