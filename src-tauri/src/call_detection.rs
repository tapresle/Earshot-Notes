mod app_calls;
mod detector;
mod follow;
mod notifications;
mod runner;
mod watch;

use std::time::Duration;

use serde::{Deserialize, Serialize};

pub use detector::{Action, Detector};
pub use follow::Follow;
pub use macos_audio::MicUser;
pub use notifications::{ask_notification, ended_notification, started_notification};
pub use runner::{ListMicUsers, Runner};
pub use watch::{CallWatch, Watch, sync, watch, watch_wanted};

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

#[cfg(test)]
mod tests;
