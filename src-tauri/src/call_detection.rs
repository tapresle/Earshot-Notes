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
mod tests;
