use std::collections::HashMap;
use std::time::{Duration, Instant};

use super::{HOLD, MicUser, RELEASE};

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

    pub(super) fn counts(&self, user: &MicUser) -> bool {
        call_app_name(&user.bundle_id).is_some()
    }

    #[cfg(test)]
    pub(super) fn with_timing(mut self, hold: Duration, release: Duration) -> Self {
        self.hold = hold;
        self.release = release;
        self
    }
}
