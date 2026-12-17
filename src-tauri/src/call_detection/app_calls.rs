use std::sync::Arc;

use tauri::{AppHandle, Manager};

use super::notifications::{ask_notification, ended_notification, started_notification};
use super::{CallStart, Calls};
use crate::commands::recording;
use crate::recording::Recorder;
use crate::store::Store;
use crate::store::settings::{CALL_START, RECORD_CALLS, STOP_WHEN_CALL_ENDS};

pub(super) struct AppCalls(pub(super) AppHandle);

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
