use std::collections::HashMap;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use macos_audio::NotificationAnswers;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::commands::recording;
use crate::recording::Recorder;
use crate::store::Store;
use crate::store::settings::{CALL_START, RECORD_CALLS, STOP_WHEN_CALL_ENDS};

pub const HOLD: Duration = Duration::from_secs(3);
pub const RELEASE: Duration = Duration::from_secs(5);
pub const ASK_FOR: Duration = Duration::from_secs(15);
pub const READ_EVERY: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CallStart {
    #[default]
    Ask,
    Record,
}

impl CallStart {
    pub fn from_setting(value: Option<&str>) -> Self {
        match value {
            Some("record") => CallStart::Record,
            _ => CallStart::Ask,
        }
    }

    pub fn as_setting(self) -> &'static str {
        match self {
            CallStart::Ask => "ask",
            CallStart::Record => "record",
        }
    }
}

const CALL_APPS: &[(&str, &str)] = &[
    ("us.zoom.xos", "Zoom"),
    ("com.tinyspeck.slackmacgap", "Slack"),
    ("com.hnc.Discord", "Discord"),
    ("com.microsoft.teams2", "Microsoft Teams"),
    ("com.microsoft.teams", "Microsoft Teams"),
    ("com.apple.avconferenced", "FaceTime"),
];

fn call_app_name(bundle_id: &str) -> Option<&'static str> {
    CALL_APPS
        .iter()
        .find(|(listed, _)| {
            bundle_id == *listed
                || bundle_id
                    .strip_prefix(listed)
                    .is_some_and(|rest| rest.starts_with('.'))
        })
        .map(|(_, name)| *name)
}

pub use macos_audio::MicUser;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Start(MicUser),
    Stop(i64),
}

struct Call {
    pid: i32,
    meeting: Option<i64>,
    released_at: Option<Instant>,
}

pub struct Detector {
    hold: Duration,
    release: Duration,
    holding_since: HashMap<i32, Instant>,
    call: Option<Call>,
}

impl Default for Detector {
    fn default() -> Self {
        Self {
            hold: HOLD,
            release: RELEASE,
            holding_since: HashMap::new(),
            call: None,
        }
    }
}

impl Detector {
    pub fn update(&mut self, users: &[MicUser], now: Instant) -> Option<Action> {
        let counted: Vec<(&MicUser, &'static str)> = users
            .iter()
            .filter_map(|u| call_app_name(&u.bundle_id).map(|name| (u, name)))
            .collect();
        self.holding_since
            .retain(|pid, _| counted.iter().any(|(u, _)| u.pid == *pid));
        for (user, _) in &counted {
            self.holding_since.entry(user.pid).or_insert(now);
        }

        if let Some(call) = &mut self.call {
            if counted.iter().any(|(u, _)| u.pid == call.pid) {
                call.released_at = None;
                return None;
            }
            let released_at = *call.released_at.get_or_insert(now);
            if now.duration_since(released_at) < self.release {
                return None;
            }
            let ended = self.call.take().and_then(|call| call.meeting);
            for since in self.holding_since.values_mut() {
                *since = now;
            }
            return ended.map(Action::Stop);
        }

        let (caller, name) = counted
            .into_iter()
            .filter(|(u, _)| now.duration_since(self.holding_since[&u.pid]) >= self.hold)
            .min_by_key(|(u, _)| self.holding_since[&u.pid])?;
        self.call = Some(Call {
            pid: caller.pid,
            meeting: None,
            released_at: None,
        });
        Some(Action::Start(MicUser {
            name: name.to_owned(),
            ..caller.clone()
        }))
    }

    pub fn started(&mut self, meeting: i64) {
        if let Some(call) = &mut self.call {
            call.meeting = Some(meeting);
        }
    }

    pub fn in_call(&self) -> bool {
        self.call.is_some()
    }

    pub fn holding_call(&self) -> bool {
        self.call
            .as_ref()
            .is_some_and(|call| call.released_at.is_none())
    }

    pub fn call_meeting(&self) -> Option<i64> {
        self.call.as_ref().and_then(|call| call.meeting)
    }

    pub fn next_deadline(&self) -> Option<Instant> {
        match &self.call {
            Some(call) => call.released_at.map(|at| at + self.release),
            None => self.holding_since.values().min().map(|at| *at + self.hold),
        }
    }

    fn counts(&self, user: &MicUser) -> bool {
        call_app_name(&user.bundle_id).is_some()
    }

    #[cfg(test)]
    fn with_timing(mut self, hold: Duration, release: Duration) -> Self {
        self.hold = hold;
        self.release = release;
        self
    }
}

pub trait Calls: Send + 'static {
    fn start(&self) -> Result<i64, String>;
    fn stop(&self, meeting_id: i64) -> bool;
    fn recording(&self) -> Option<i64>;
    fn notify_started(&self, app_name: &str);
    fn notify_ended(&self, app_name: &str);
    fn record_calls(&self) -> bool;
    fn stop_when_call_ends(&self) -> bool;
    fn call_start(&self) -> CallStart;
    fn ask(&self, id: &str, app_name: &str) -> bool;
    fn withdraw(&self, id: &str);
}

struct Asking {
    id: String,
    app_name: String,
    until: Instant,
}

pub struct Follow {
    detector: Detector,
    ask_for: Duration,
    asking: Option<Asking>,
    ids: String,
    asked: u64,
    seen: Vec<MicUser>,
    call_app: String,
    yours: Option<i64>,
}

impl Follow {
    pub fn new(detector: Detector, ids: impl Into<String>) -> Self {
        Self {
            detector,
            ids: ids.into(),
            ask_for: ASK_FOR,
            asking: None,
            asked: 0,
            seen: Vec::new(),
            call_app: String::new(),
            yours: None,
        }
    }

    pub fn update(&mut self, users: &[MicUser], now: Instant, calls: &impl Calls) {
        if let Some(change) = self.note(users) {
            log::info!("apps using the microphone: {change}");
        }
        match self.detector.update(users, now) {
            Some(Action::Start(user)) => {
                self.call_app = user.name.clone();
                if !self.follow_your_recording(calls) && calls.record_calls() {
                    match calls.call_start() {
                        CallStart::Record => self.record(&user.name, calls, true),
                        CallStart::Ask => self.ask(&user.name, now, calls),
                    }
                }
            }
            Some(Action::Stop(meeting_id)) => self.ended(meeting_id, calls),
            None => {
                self.follow_your_recording(calls);
            }
        }
        if !self.detector.in_call() {
            self.withdraw(calls, "the call ended");
        }
    }

    fn follow_your_recording(&mut self, calls: &impl Calls) -> bool {
        if !self.detector.holding_call() {
            return false;
        }
        let Some(meeting_id) = calls.recording() else {
            return false;
        };
        if self.detector.call_meeting() == Some(meeting_id) || !calls.stop_when_call_ends() {
            return false;
        }
        log::info!(
            "the recording of meeting {meeting_id} stops when the call in {} ends",
            self.call_app
        );
        self.detector.started(meeting_id);
        self.yours = Some(meeting_id);
        true
    }

    fn ended(&mut self, meeting_id: i64, calls: &impl Calls) {
        let yours = self.yours.take() == Some(meeting_id);
        if yours && !calls.stop_when_call_ends() {
            log::info!(
                "the call in meeting {meeting_id} ended, but recordings you start no longer stop when a call ends"
            );
            return;
        }
        log::info!("the call recorded in meeting {meeting_id} ended");
        if calls.stop(meeting_id) {
            calls.notify_ended(&self.call_app);
        }
    }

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

    pub fn expire(&mut self, now: Instant, calls: &impl Calls) {
        if self
            .asking
            .as_ref()
            .is_some_and(|asking| now >= asking.until)
        {
            self.withdraw(calls, "no one answered in time");
        }
    }

    pub fn finish(&mut self, calls: &impl Calls) {
        self.withdraw(calls, "calls are no longer watched");
    }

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

pub type ListMicUsers = Box<dyn Fn() -> Result<Vec<MicUser>, String> + Send>;

enum Signal {
    Changed,
    Answer { id: String, record: bool },
    Stop,
}

pub struct Runner {
    signals: Sender<Signal>,
    thread: Option<JoinHandle<()>>,
}

impl Runner {
    pub fn spawn(
        follow: Follow,
        list: ListMicUsers,
        calls: impl Calls,
        read_every: Duration,
    ) -> std::io::Result<Self> {
        let (signals, received) = channel();
        let thread = thread::Builder::new()
            .name("call-detection".into())
            .spawn(move || run(follow, list, calls, read_every, received))?;
        Ok(Self {
            signals,
            thread: Some(thread),
        })
    }

    pub fn recheck(&self) {
        let _ = self.signals.send(Signal::Changed);
    }

    pub fn on_answer(&self) -> impl Fn(&str, bool) + Send + Sync + 'static {
        let signals = self.signals.clone();
        move |id, record| {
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

fn run(
    mut follow: Follow,
    list: ListMicUsers,
    calls: impl Calls,
    read_every: Duration,
    signals: Receiver<Signal>,
) {
    loop {
        match list() {
            Ok(users) => follow.update(&users, Instant::now(), &calls),
            Err(error) => log::warn!("couldn't list the apps using the microphone: {error}"),
        }
        let next_read = Instant::now() + read_every;
        loop {
            follow.expire(Instant::now(), &calls);
            let wake = follow
                .next_deadline()
                .map_or(next_read, |at| at.min(next_read));
            let signal = match signals.recv_timeout(wake.saturating_duration_since(Instant::now()))
            {
                Ok(signal) => signal,
                Err(RecvTimeoutError::Timeout) => Signal::Changed,
                Err(RecvTimeoutError::Disconnected) => Signal::Stop,
            };
            match signal {
                Signal::Changed => break,
                Signal::Answer { id, record } => follow.answer(&id, record, Instant::now(), &calls),
                Signal::Stop => return follow.finish(&calls),
            }
        }
        for signal in signals.try_iter() {
            match signal {
                Signal::Changed => {}
                Signal::Answer { id, record } => follow.answer(&id, record, Instant::now(), &calls),
                Signal::Stop => return follow.finish(&calls),
            }
        }
    }
}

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

pub fn ended_notification(app_name: &str) -> (String, String) {
    let (heading, user) = match app_name.trim() {
        "" => ("Stopped recording: call ended".to_owned(), "the app"),
        name => (format!("Stopped recording: {name} call ended"), name),
    };
    (
        heading,
        format!(
            "Earshot Notes stopped recording {} seconds after {user} let go of the microphone.",
            RELEASE.as_secs()
        ),
    )
}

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

pub trait Watch: Send {
    fn recheck(&self);
}

#[derive(Default)]
pub struct CallWatch(Mutex<Watched>);

#[derive(Default)]
struct Watched {
    running: Option<Box<dyn Watch>>,
    stopped: bool,
}

impl CallWatch {
    pub fn set(
        &self,
        on: impl FnOnce() -> bool,
        start: impl FnOnce() -> Result<Box<dyn Watch>, String>,
    ) -> Result<(), String> {
        let mut watched = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let on = !watched.stopped && on();
        if let (true, Some(watch)) = (on, watched.running.as_ref()) {
            watch.recheck();
        }
        match (on, watched.running.is_some()) {
            (true, false) => watched.running = Some(start()?),
            (false, true) => drop(watched.running.take()),
            _ => {}
        }
        Ok(())
    }

    pub fn stop(&self) {
        let mut watched = self.0.lock().unwrap_or_else(|e| e.into_inner());
        watched.stopped = true;
        drop(watched.running.take());
    }
}

pub fn watch_wanted(calls: &impl Calls) -> bool {
    calls.record_calls() || (calls.recording().is_some() && calls.stop_when_call_ends())
}

pub fn sync(app: &AppHandle) -> Result<(), String> {
    app.state::<CallWatch>()
        .set(|| watch_wanted(&AppCalls(app.clone())), || watch(app))
}

struct Watching<R, A> {
    runner: Option<R>,
    answers: Option<A>,
}

impl<R, A> Watching<R, A> {
    fn new(runner: R, answers: A) -> Self {
        Self {
            runner: Some(runner),
            answers: Some(answers),
        }
    }
}

impl<A: Send> Watch for Watching<Runner, A> {
    fn recheck(&self) {
        if let Some(runner) = &self.runner {
            runner.recheck();
        }
    }
}

impl<R, A> Drop for Watching<R, A> {
    fn drop(&mut self) {
        drop(self.answers.take());
        drop(self.runner.take());
    }
}

pub fn watch(app: &AppHandle) -> Result<Box<dyn Watch>, String> {
    let detector = Detector::default();
    let started = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let runner = Runner::spawn(
        Follow::new(detector, format!("earshot-call-{started}")),
        Box::new(macos_audio::mic_users),
        AppCalls(app.clone()),
        READ_EVERY,
    )
    .map_err(|e| e.to_string())?;
    let answers = NotificationAnswers::start(runner.on_answer());
    macos_audio::request_notifications();
    Ok(Box::new(Watching::new(runner, answers)))
}

struct AppCalls(AppHandle);

impl Calls for AppCalls {
    fn start(&self) -> Result<i64, String> {
        if let Some(meeting_id) = self.0.state::<Arc<Recorder>>().active_meeting() {
            return Err(format!("meeting {meeting_id} is already recording"));
        }
        recording::record_new_meeting(&self.0, "")
    }

    fn stop(&self, meeting_id: i64) -> bool {
        match recording::stop_meeting(&self.0, meeting_id) {
            Ok(stopped) => stopped.is_some(),
            Err(error) => {
                log::error!(
                    "couldn't stop recording meeting {meeting_id} after its call ended: {}",
                    error.message
                );
                false
            }
        }
    }

    fn recording(&self) -> Option<i64> {
        self.0.state::<Arc<Recorder>>().active_meeting()
    }

    fn notify_started(&self, app_name: &str) {
        let (title, body) = started_notification(app_name);
        if let Err(error) = macos_audio::notify(&title, &body) {
            log::warn!("the call's recording started without a notification: {error}");
        }
    }

    fn notify_ended(&self, app_name: &str) {
        let (title, body) = ended_notification(app_name);
        if let Err(error) = macos_audio::notify(&title, &body) {
            log::warn!("the call's recording stopped without a notification: {error}");
        }
    }

    fn record_calls(&self) -> bool {
        match self.0.state::<Arc<Store>>().switch(RECORD_CALLS) {
            Ok(on) => on,
            Err(error) => {
                log::warn!(
                    "couldn't read whether to record calls, so calls aren't recorded: {error}"
                );
                false
            }
        }
    }

    fn stop_when_call_ends(&self) -> bool {
        match self
            .0
            .state::<Arc<Store>>()
            .switch_on_by_default(STOP_WHEN_CALL_ENDS)
        {
            Ok(on) => on,
            Err(error) => {
                log::warn!(
                    "couldn't read whether to stop recording when a call ends, so it doesn't: {error}"
                );
                false
            }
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
    use std::sync::Condvar;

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

    fn teams() -> MicUser {
        app(50, "com.microsoft.teams2", "Microsoft Teams")
    }

    fn system_services() -> Vec<MicUser> {
        [
            "com.apple.assistantd",
            "com.apple.Siri",
            "com.apple.corespeechd",
            "com.apple.SpeechRecognitionCore.speechrecognitiond",
            "com.apple.SpeechRecognitionCore.brokerd",
            "com.apple.replayd",
        ]
        .iter()
        .enumerate()
        .map(|(i, bundle)| app(100 + i as i32, bundle, "Service"))
        .collect()
    }

    fn secs(s: f64) -> Duration {
        Duration::from_secs_f64(s)
    }

    struct Clock {
        start: Instant,
        detector: Detector,
    }

    impl Clock {
        fn new() -> Self {
            Self {
                start: Instant::now(),
                detector: Detector::default(),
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
    fn starts_for_each_call_app_and_its_helpers_under_the_app_s_name() {
        for (bundle_id, process_name, call_name) in [
            ("us.zoom.xos", "zoom.us", "Zoom"),
            ("com.tinyspeck.slackmacgap", "Slack", "Slack"),
            ("com.tinyspeck.slackmacgap.helper", "Slack", "Slack"),
            ("com.hnc.Discord", "Discord", "Discord"),
            ("com.hnc.Discord.helper.Renderer", "Discord", "Discord"),
            ("com.microsoft.teams2", "Microsoft Teams", "Microsoft Teams"),
            (
                "com.microsoft.teams",
                "Microsoft Teams classic",
                "Microsoft Teams",
            ),
            ("com.apple.avconferenced", "avconferenced", "FaceTime"),
        ] {
            let mut clock = Clock::new();
            let user = app(20, bundle_id, process_name);
            clock.at(0.0, std::slice::from_ref(&user));
            assert_eq!(
                clock.at(3.0, &[user]),
                Some(Action::Start(app(20, bundle_id, call_name))),
                "{bundle_id}"
            );
        }
    }

    #[test]
    fn never_starts_for_a_browser_or_another_app_that_is_not_a_call_app() {
        let mut clock = Clock::new();
        let others = [
            browser(),
            app(31, "com.example.recorder", "Example Recorder"),
            app(32, "us.zoom.xosfake", "Not Zoom"),
            app(33, "com.hnc.Discordant", "Not Discord"),
            app(34, "", "tool"),
        ];
        clock.at(0.0, &others);
        assert_eq!(clock.at(60.0, &others), None);
        assert_eq!(clock.deadline(), None);
    }

    #[test]
    fn a_short_use_of_the_microphone_never_starts_a_call() {
        let mut clock = Clock::new();
        clock.at(0.0, &[zoom()]);
        assert_eq!(clock.at(2.0, &[]), None);
        assert_eq!(clock.deadline(), None);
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
    fn never_starts_for_system_services() {
        let mut clock = Clock::new();
        clock.at(0.0, &system_services());
        assert_eq!(clock.at(60.0, &system_services()), None);
    }

    #[test]
    fn starts_once_per_call() {
        let mut clock = Clock::recording_zoom();
        assert_eq!(clock.at(10.0, &[zoom()]), None);
        assert_eq!(clock.at(20.0, &[zoom(), teams()]), None);
    }

    #[test]
    fn the_app_that_held_the_microphone_longest_starts_the_call() {
        for later in [vec![teams(), zoom()], vec![zoom(), teams()]] {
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
        assert_eq!(clock.at(30.0, &[teams()]), None);
        assert_eq!(clock.at(35.0, &[teams()]), Some(Action::Stop(7)));
        assert_eq!(clock.at(37.0, &[teams()]), None);
        assert_eq!(clock.at(38.0, &[teams()]), Some(Action::Start(teams())));
    }

    #[test]
    fn a_brief_release_such_as_a_microphone_switch_keeps_the_call_going() {
        let mut clock = Clock::recording_zoom();
        assert_eq!(clock.at(30.0, &[]), None);
        assert_eq!(clock.at(31.0, &[zoom()]), None);
        assert_eq!(clock.deadline(), None);
        assert_eq!(clock.at(40.0, &[]), None);
        assert_eq!(clock.at(44.0, &[]), None);
        assert_eq!(clock.at(45.0, &[]), Some(Action::Stop(7)));
    }

    #[test]
    fn a_call_that_started_no_recording_ends_without_a_stop() {
        let mut clock = Clock::new();
        clock.at(0.0, &[zoom()]);
        assert_eq!(clock.at(3.0, &[zoom()]), Some(Action::Start(zoom())));
        assert_eq!(clock.at(30.0, &[zoom()]), None);
        assert_eq!(clock.at(40.0, &[]), None);
        assert_eq!(clock.at(45.0, &[]), None);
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

    struct FakeWatch {
        stopped: Arc<AtomicBool>,
        rechecks: Arc<AtomicUsize>,
    }

    impl Watch for FakeWatch {
        fn recheck(&self) {
            self.rechecks.fetch_add(1, Ordering::SeqCst);
        }
    }

    impl Drop for FakeWatch {
        fn drop(&mut self) {
            self.stopped.store(true, Ordering::SeqCst);
        }
    }

    impl Watch for () {
        fn recheck(&self) {}
    }

    #[test]
    fn the_call_watch_starts_once_when_turned_on_and_stops_when_turned_off() {
        let watch = CallWatch::default();
        let starts = AtomicUsize::new(0);
        let stopped = Arc::new(AtomicBool::new(false));
        let rechecks = Arc::new(AtomicUsize::new(0));
        let start = || {
            starts.fetch_add(1, Ordering::SeqCst);
            Ok(Box::new(FakeWatch {
                stopped: Arc::clone(&stopped),
                rechecks: Arc::clone(&rechecks),
            }) as Box<dyn Watch>)
        };

        watch.set(|| false, start).unwrap();
        assert_eq!(starts.load(Ordering::SeqCst), 0);

        watch.set(|| true, start).unwrap();
        assert_eq!(rechecks.load(Ordering::SeqCst), 0);
        watch.set(|| true, start).unwrap();
        assert_eq!(starts.load(Ordering::SeqCst), 1);
        assert_eq!(rechecks.load(Ordering::SeqCst), 1);
        assert!(!stopped.load(Ordering::SeqCst));

        watch.set(|| false, start).unwrap();
        assert!(stopped.load(Ordering::SeqCst));
    }

    #[test]
    fn the_call_watch_never_starts_again_once_stopped_for_quitting() {
        let watch = CallWatch::default();
        let stopped = Arc::new(AtomicBool::new(false));
        let start = || {
            Ok(Box::new(FakeWatch {
                stopped: Arc::clone(&stopped),
                rechecks: Arc::new(AtomicUsize::new(0)),
            }) as Box<dyn Watch>)
        };
        watch.set(|| true, start).unwrap();

        watch.stop();
        assert!(stopped.load(Ordering::SeqCst));

        let started = AtomicBool::new(false);
        watch
            .set(
                || true,
                || {
                    started.store(true, Ordering::SeqCst);
                    Ok(Box::new(()) as Box<dyn Watch>)
                },
            )
            .unwrap();
        assert!(!started.load(Ordering::SeqCst));
    }

    #[test]
    fn the_call_watch_stays_off_when_it_cannot_start() {
        let watch = CallWatch::default();
        assert_eq!(
            watch.set(|| true, || Err("no Core Audio".into())),
            Err("no Core Audio".into())
        );
        let started = AtomicBool::new(false);
        watch
            .set(
                || true,
                || {
                    started.store(true, Ordering::SeqCst);
                    Ok(Box::new(()) as Box<dyn Watch>)
                },
            )
            .unwrap();
        assert!(started.load(Ordering::SeqCst));
    }

    #[test]
    fn watches_while_recording_calls_or_while_you_record_with_stopping_on() {
        for (record_calls, stop_when_call_ends, recording, wanted) in [
            (true, false, None, true),
            (false, true, None, false),
            (false, true, Some(9), true),
            (false, false, Some(9), false),
        ] {
            let calls = FakeCalls {
                record_calls,
                ..FakeCalls::recording_yours(recording)
            };
            calls.set_stop_when_call_ends(stop_when_call_ends);
            assert_eq!(
                watch_wanted(&calls),
                wanted,
                "record calls {record_calls}, stop when a call ends {stop_when_call_ends}, recording {recording:?}"
            );
        }
    }

    struct Part(&'static str, Arc<Mutex<Vec<&'static str>>>);

    impl Drop for Part {
        fn drop(&mut self) {
            self.1.lock().unwrap().push(self.0);
        }
    }

    #[test]
    fn watching_stops_the_answers_before_the_runner_they_signal() {
        let stopped = Arc::new(Mutex::new(Vec::new()));
        let part = |name| Part(name, Arc::clone(&stopped));

        drop(Watching::new(part("runner"), part("answers")));

        assert_eq!(*stopped.lock().unwrap(), ["answers", "runner"]);
    }

    const WAIT_LIMIT: Duration = Duration::from_secs(30);

    #[derive(Clone, Default)]
    struct Log {
        events: Vec<String>,
        recording_reads: usize,
    }

    #[derive(Clone, Default)]
    struct FakeCalls {
        log: Arc<(Mutex<Log>, Condvar)>,
        refuse: bool,
        cannot_ask: bool,
        start_as: Arc<Mutex<CallStart>>,
        record_calls: bool,
        stop_when_call_ends: Arc<Mutex<bool>>,
        recording: Arc<Mutex<Option<i64>>>,
    }

    impl FakeCalls {
        fn starting_as(start_as: CallStart) -> Self {
            Self {
                start_as: Arc::new(Mutex::new(start_as)),
                record_calls: true,
                stop_when_call_ends: Arc::new(Mutex::new(true)),
                ..Self::default()
            }
        }

        fn recording_yours(meeting_id: Option<i64>) -> Self {
            Self {
                stop_when_call_ends: Arc::new(Mutex::new(true)),
                recording: Arc::new(Mutex::new(meeting_id)),
                ..Self::default()
            }
        }

        fn record_yours(&self, meeting_id: Option<i64>) {
            *self.recording.lock().unwrap() = meeting_id;
        }

        fn set_stop_when_call_ends(&self, on: bool) {
            *self.stop_when_call_ends.lock().unwrap() = on;
        }

        fn write(&self, change: impl FnOnce(&mut Log)) {
            let (log, changed) = &*self.log;
            change(&mut log.lock().unwrap());
            changed.notify_all();
        }

        fn push(&self, event: String) {
            self.write(|log| log.events.push(event));
        }

        fn events(&self) -> Vec<String> {
            self.log.0.lock().unwrap().events.clone()
        }

        fn wait_until(&self, done: impl Fn(&Log) -> bool) -> Log {
            let (log, changed) = &*self.log;
            let (log, _) = changed
                .wait_timeout_while(log.lock().unwrap(), WAIT_LIMIT, |log| !done(log))
                .unwrap();
            log.clone()
        }

        fn wait_for(&self, expected: &[&str]) {
            let log = self.wait_until(|log| log.events == expected);
            assert_eq!(log.events, expected);
        }

        fn wait_for_recording_read(&self) {
            let log = self.wait_until(|log| log.recording_reads > 0);
            assert!(
                log.recording_reads > 0,
                "the runner never read your recording"
            );
        }
    }

    impl Calls for FakeCalls {
        fn start(&self) -> Result<i64, String> {
            self.push("start".into());
            if self.refuse {
                Err("already recording".into())
            } else {
                self.record_yours(Some(7));
                Ok(7)
            }
        }

        fn stop(&self, meeting_id: i64) -> bool {
            self.push(format!("stop {meeting_id}"));
            let mut recording = self.recording.lock().unwrap();
            recording.take_if(|active| *active == meeting_id).is_some()
        }

        fn recording(&self) -> Option<i64> {
            self.write(|log| log.recording_reads += 1);
            *self.recording.lock().unwrap()
        }

        fn notify_started(&self, app_name: &str) {
            self.push(format!("notify {app_name}"));
        }

        fn notify_ended(&self, app_name: &str) {
            self.push(format!("ended {app_name}"));
        }

        fn record_calls(&self) -> bool {
            self.record_calls
        }

        fn stop_when_call_ends(&self) -> bool {
            *self.stop_when_call_ends.lock().unwrap()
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

    struct Script {
        start: Instant,
        follow: Follow,
        calls: FakeCalls,
    }

    impl Script {
        fn new(calls: FakeCalls) -> Self {
            Self {
                start: Instant::now(),
                follow: Follow::new(Detector::default(), "earshot-call"),
                calls,
            }
        }

        fn recording_yours() -> Self {
            Self::new(FakeCalls::recording_yours(Some(9)))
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

        script.at(30.0, &[]);
        script.at(35.0, &[]);
        assert_eq!(
            script.calls.events(),
            ["ask earshot-call-1 Zoom", "start", "stop 7", "ended Zoom"]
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
        script.at(20.0, &[teams()]);
        script.at(23.0, &[teams()]);
        script.answer(24.0, "earshot-call-1", true);
        assert_eq!(
            script.calls.events(),
            [
                "ask earshot-call-1 Zoom",
                "withdraw earshot-call-1",
                "ask earshot-call-2 Microsoft Teams",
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
            [
                "start",
                "notify Zoom",
                "stop 7",
                "ended Zoom",
                "ask earshot-call-1 Zoom"
            ]
        );
    }

    #[test]
    fn numbers_questions_under_the_prefix_it_was_given() {
        let calls = FakeCalls::starting_as(CallStart::Ask);
        let mut follow = Follow::new(Detector::default(), "earshot-call-1764700000000");
        let start = Instant::now();
        follow.update(&[zoom()], start, &calls);
        follow.update(&[zoom()], start + secs(3.0), &calls);
        assert_eq!(calls.events(), ["ask earshot-call-1764700000000-1 Zoom"]);
    }

    #[test]
    fn describes_the_apps_using_the_microphone_only_when_they_change() {
        let mut follow = Follow::new(Detector::default(), "earshot-call");
        let speech = app(50, "com.apple.corespeechd", "corespeechd");
        assert_eq!(follow.note(&[]), None);
        assert_eq!(
            follow.note(&[zoom(), speech.clone()]).as_deref(),
            Some(
                "Zoom (us.zoom.xos, pid 20); corespeechd (com.apple.corespeechd, pid 50, ignored)"
            )
        );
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

    fn earshot() -> MicUser {
        app(OWN_PID, OWN_BUNDLE, "Earshot Notes")
    }

    #[test]
    fn stops_your_recording_five_seconds_after_its_call_releases_the_microphone() {
        let mut script = Script::recording_yours();
        script.at(0.0, &[zoom()]);
        script.at(3.0, &[zoom()]);
        script.at(30.0, &[]);
        assert_eq!(script.deadline(), Some(35.0));
        script.at(34.9, &[]);
        assert!(script.calls.events().is_empty());

        script.at(35.0, &[]);
        assert_eq!(script.calls.events(), ["stop 9", "ended Zoom"]);
        assert_eq!(script.calls.recording(), None);
    }

    #[test]
    fn stops_your_recording_five_seconds_after_its_call_app_quits() {
        let mut script = Script::recording_yours();
        script.at(0.0, &[zoom()]);
        script.at(3.0, &[zoom()]);
        script.at(30.0, &[browser()]);
        script.at(34.9, &[browser()]);
        assert!(script.calls.events().is_empty());

        script.at(35.0, &[browser()]);
        assert_eq!(script.calls.events(), ["stop 9", "ended Zoom"]);
    }

    #[test]
    fn an_app_that_holds_the_microphone_under_three_seconds_does_not_become_the_call() {
        let mut script = Script::recording_yours();
        script.at(0.0, &[zoom()]);
        script.at(2.9, &[]);
        script.at(60.0, &[]);
        assert!(script.calls.events().is_empty());
        assert_eq!(script.calls.recording(), Some(9));
        assert_eq!(script.deadline(), None);
    }

    #[test]
    fn a_browser_never_becomes_the_call_of_your_recording() {
        let mut script = Script::recording_yours();
        script.at(0.0, &[browser()]);
        script.at(10.0, &[browser()]);
        script.at(20.0, &[]);
        script.at(30.0, &[]);
        assert!(script.calls.events().is_empty());
        assert_eq!(script.calls.recording(), Some(9));
    }

    #[test]
    fn earshot_and_system_services_never_become_the_call() {
        let mut script = Script::recording_yours();
        let mut users = vec![earshot(), app(40, OWN_BUNDLE, "Earshot Notes")];
        users.extend(system_services());
        script.at(0.0, &users);
        script.at(60.0, &users);
        script.at(70.0, &[]);
        script.at(80.0, &[]);
        assert!(script.calls.events().is_empty());
        assert_eq!(script.calls.recording(), Some(9));
    }

    #[test]
    fn a_recording_with_no_call_never_stops() {
        let mut script = Script::recording_yours();
        script.at(0.0, &[earshot()]);
        assert_eq!(script.deadline(), None);
        script.at(3600.0, &[]);
        assert!(script.calls.events().is_empty());
        assert_eq!(script.calls.recording(), Some(9));
    }

    #[test]
    fn with_the_setting_off_your_recording_never_stops() {
        let mut script = Script::recording_yours();
        script.calls.set_stop_when_call_ends(false);
        script.at(0.0, &[zoom()]);
        script.at(3.0, &[zoom()]);
        script.at(30.0, &[]);
        script.at(35.0, &[]);
        script.at(60.0, &[]);
        assert!(script.calls.events().is_empty());
        assert_eq!(script.calls.recording(), Some(9));
    }

    #[test]
    fn while_recording_calls_a_call_during_your_recording_follows_it_instead_of_asking() {
        let mut script = Script::asking();
        script.calls.record_yours(Some(9));
        script.at(0.0, &[zoom()]);
        script.at(3.0, &[zoom()]);
        assert!(script.calls.events().is_empty());
        script.at(30.0, &[]);
        script.at(35.0, &[]);
        assert_eq!(script.calls.events(), ["stop 9", "ended Zoom"]);
    }

    #[test]
    fn with_the_setting_off_a_call_during_your_recording_asks_as_before() {
        let mut script = Script::asking();
        script.calls.record_yours(Some(9));
        script.calls.set_stop_when_call_ends(false);
        script.at(0.0, &[zoom()]);
        script.at(3.0, &[zoom()]);
        script.at(30.0, &[]);
        script.at(35.0, &[]);
        assert_eq!(
            script.calls.events(),
            ["ask earshot-call-1 Zoom", "withdraw earshot-call-1"]
        );
        assert_eq!(script.calls.recording(), Some(9));
    }

    #[test]
    fn turning_the_setting_off_during_the_call_keeps_your_recording() {
        let mut script = Script::recording_yours();
        script.at(0.0, &[zoom()]);
        script.at(3.0, &[zoom()]);
        script.calls.set_stop_when_call_ends(false);
        script.at(30.0, &[]);
        script.at(35.0, &[]);
        assert!(script.calls.events().is_empty());
        assert_eq!(script.calls.recording(), Some(9));
    }

    #[test]
    fn with_the_setting_off_a_recording_that_a_call_started_still_stops() {
        let mut script = Script::new(FakeCalls::starting_as(CallStart::Record));
        script.calls.set_stop_when_call_ends(false);
        script.at(0.0, &[zoom()]);
        script.at(3.0, &[zoom()]);
        script.at(30.0, &[]);
        script.at(35.0, &[]);
        assert_eq!(
            script.calls.events(),
            ["start", "notify Zoom", "stop 7", "ended Zoom"]
        );
    }

    #[test]
    fn switching_microphones_during_the_call_keeps_your_recording() {
        let mut script = Script::recording_yours();
        script.at(0.0, &[zoom(), earshot()]);
        script.at(3.0, &[zoom(), earshot()]);
        script.at(30.0, &[]);
        script.at(30.5, &[earshot()]);
        script.at(31.0, &[zoom(), earshot()]);
        assert_eq!(script.deadline(), None);
        script.at(40.0, &[zoom(), earshot()]);
        assert!(script.calls.events().is_empty());

        script.at(50.0, &[earshot()]);
        script.at(54.9, &[earshot()]);
        assert!(script.calls.events().is_empty());
        script.at(55.0, &[earshot()]);
        assert_eq!(script.calls.events(), ["stop 9", "ended Zoom"]);
    }

    #[test]
    fn a_recording_you_start_during_a_call_stops_when_that_call_ends() {
        let mut script = Script::new(FakeCalls::recording_yours(None));
        script.at(0.0, &[zoom()]);
        script.at(3.0, &[zoom()]);
        script.calls.record_yours(Some(9));
        script.at(10.0, &[zoom()]);
        script.at(30.0, &[]);
        script.at(35.0, &[]);
        assert_eq!(script.calls.events(), ["stop 9", "ended Zoom"]);
    }

    #[test]
    fn a_recording_you_start_after_the_call_lets_go_is_not_stopped_by_it() {
        let mut script = Script::new(FakeCalls::recording_yours(None));
        script.at(0.0, &[zoom()]);
        script.at(3.0, &[zoom()]);
        script.at(30.0, &[]);
        script.calls.record_yours(Some(9));
        script.at(31.0, &[]);
        script.at(35.0, &[]);
        script.at(60.0, &[]);
        assert!(script.calls.events().is_empty());
        assert_eq!(script.calls.recording(), Some(9));
    }

    #[test]
    fn stopping_your_recording_before_the_call_ends_shows_no_notification() {
        let mut script = Script::recording_yours();
        script.at(0.0, &[zoom()]);
        script.at(3.0, &[zoom()]);
        script.at(30.0, &[]);
        script.calls.record_yours(None);
        script.at(35.0, &[]);
        assert_eq!(script.calls.events(), ["stop 9"]);
    }

    #[test]
    fn a_new_recording_you_start_as_the_call_ends_keeps_recording() {
        let mut script = Script::recording_yours();
        script.at(0.0, &[zoom()]);
        script.at(3.0, &[zoom()]);
        script.at(30.0, &[]);
        script.calls.record_yours(Some(10));
        script.at(32.0, &[]);
        script.at(35.0, &[]);
        assert_eq!(script.calls.events(), ["stop 9"]);
        assert_eq!(script.calls.recording(), Some(10));
    }

    #[test]
    fn a_new_recording_you_start_while_the_call_continues_stops_when_it_ends() {
        let mut script = Script::recording_yours();
        script.at(0.0, &[zoom()]);
        script.at(3.0, &[zoom()]);
        script.calls.record_yours(Some(10));
        script.at(10.0, &[zoom()]);
        script.at(30.0, &[]);
        script.at(35.0, &[]);
        assert_eq!(script.calls.events(), ["stop 10", "ended Zoom"]);
    }

    #[test]
    fn the_notification_names_the_call_that_ended_the_recording() {
        assert_eq!(
            ended_notification("Zoom"),
            (
                "Stopped recording: Zoom call ended".into(),
                "Earshot Notes stopped recording 5 seconds after Zoom let go of the microphone."
                    .into()
            )
        );
        assert_eq!(
            ended_notification(" "),
            (
                "Stopped recording: call ended".into(),
                "Earshot Notes stopped recording 5 seconds after the app let go of the microphone."
                    .into()
            )
        );
    }

    fn spawn_runner(
        calls: &FakeCalls,
        ask_for: f64,
        read_every: f64,
    ) -> (Arc<Mutex<Vec<MicUser>>>, Runner) {
        let users = Arc::new(Mutex::new(Vec::new()));
        let listed = Arc::clone(&users);
        let detector = Detector::default().with_timing(secs(0.03), secs(0.06));
        let runner = Runner::spawn(
            Follow::new(detector, "earshot-call").with_ask_for(secs(ask_for)),
            Box::new(move || Ok(listed.lock().unwrap().clone())),
            calls.clone(),
            secs(read_every),
        )
        .unwrap();
        (users, runner)
    }

    #[test]
    fn the_runner_asks_and_records_when_you_choose_record() {
        let calls = FakeCalls::starting_as(CallStart::Ask);
        let (users, runner) = spawn_runner(&calls, 60.0, 60.0);
        *users.lock().unwrap() = vec![zoom()];
        runner.recheck();
        calls.wait_for(&["ask earshot-call-1 Zoom"]);

        runner.on_answer()("earshot-call-1", true);
        calls.wait_for(&["ask earshot-call-1 Zoom", "start"]);

        users.lock().unwrap().clear();
        runner.recheck();
        calls.wait_for(&["ask earshot-call-1 Zoom", "start", "stop 7", "ended Zoom"]);
    }

    #[test]
    fn the_runner_takes_back_an_unanswered_question_on_its_own() {
        let calls = FakeCalls::starting_as(CallStart::Ask);
        let (users, runner) = spawn_runner(&calls, 0.1, 60.0);
        *users.lock().unwrap() = vec![zoom()];
        runner.recheck();
        calls.wait_for(&["ask earshot-call-1 Zoom", "withdraw earshot-call-1"]);
    }

    #[test]
    fn stopping_the_runner_takes_back_an_open_question() {
        let calls = FakeCalls::starting_as(CallStart::Ask);
        let (users, runner) = spawn_runner(&calls, 60.0, 60.0);
        *users.lock().unwrap() = vec![zoom()];
        runner.recheck();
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
        let (users, runner) = spawn_runner(&calls, 0.1, 60.0);
        *users.lock().unwrap() = vec![zoom()];
        runner.recheck();
        calls.wait_for(&["start", "notify Zoom"]);

        users.lock().unwrap().clear();
        runner.recheck();
        calls.wait_for(&["start", "notify Zoom", "stop 7", "ended Zoom"]);
    }

    #[test]
    fn the_runner_finds_a_call_and_its_end_with_no_change_signal() {
        let calls = FakeCalls::starting_as(CallStart::Record);
        let (users, _runner) = spawn_runner(&calls, 0.1, 0.02);
        thread::sleep(Duration::from_millis(50));

        *users.lock().unwrap() = vec![zoom()];
        calls.wait_for(&["start", "notify Zoom"]);

        users.lock().unwrap().clear();
        calls.wait_for(&["start", "notify Zoom", "stop 7", "ended Zoom"]);
    }

    #[test]
    fn the_runner_stops_your_recording_when_its_call_ends_without_recording_calls() {
        let calls = FakeCalls::recording_yours(Some(9));
        let (users, runner) = spawn_runner(&calls, 0.1, 60.0);
        *users.lock().unwrap() = vec![zoom()];
        runner.recheck();
        calls.wait_for_recording_read();
        assert!(calls.events().is_empty());

        users.lock().unwrap().clear();
        runner.recheck();
        calls.wait_for(&["stop 9", "ended Zoom"]);
    }

    #[test]
    fn the_runner_neither_notifies_nor_stops_a_call_it_could_not_record() {
        let calls = FakeCalls {
            refuse: true,
            ..FakeCalls::starting_as(CallStart::Record)
        };
        let (users, runner) = spawn_runner(&calls, 0.1, 60.0);
        *users.lock().unwrap() = vec![zoom()];
        runner.recheck();
        calls.wait_for(&["start"]);
        users.lock().unwrap().clear();
        runner.recheck();
        thread::sleep(Duration::from_millis(150));
        assert_eq!(calls.events(), ["start"]);
    }

    #[test]
    fn dropping_the_runner_stops_it_while_it_waits_on_a_deadline() {
        let calls = FakeCalls::starting_as(CallStart::Record);
        let (users, runner) = spawn_runner(&calls, 0.1, 60.0);
        *users.lock().unwrap() = vec![zoom()];
        runner.recheck();
        drop(runner);
        thread::sleep(Duration::from_millis(100));
        assert!(calls.events().is_empty());
    }
}
