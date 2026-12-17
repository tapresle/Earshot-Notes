use std::time::{Duration, Instant};

use super::detector::{Action, Detector};
use super::{ASK_FOR, CallStart, Calls, MicUser};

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

    pub(super) fn note(&mut self, users: &[MicUser]) -> Option<String> {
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
    pub(super) fn with_ask_for(mut self, ask_for: Duration) -> Self {
        self.ask_for = ask_for;
        self
    }
}
