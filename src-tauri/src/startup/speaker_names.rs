use std::sync::Arc;

use tauri::Manager;

use crate::recording::Recorder;
use crate::speakers::{MacCallWindows, Poller, SpeakerNames};
use crate::store::Store;

pub(crate) fn watch_speakers(app: &tauri::AppHandle, names: Arc<SpeakerNames>) {
    let settings = app.clone();
    let recorder = app.clone();
    let poller = Poller::new(
        MacCallWindows,
        Box::new(move |call| {
            settings
                .state::<Arc<Store>>()
                .switch(call.setting())
                .inspect_err(|error| {
                    log::debug!("couldn't read the {} speaker setting: {error}", call.name())
                })
                .unwrap_or(false)
        }),
        Box::new(move || {
            let meeting_id = recorder.state::<Arc<Recorder>>().active_meeting()?;
            let offset_ms = recorder
                .state::<Arc<Store>>()
                .recording_offset(meeting_id)
                .ok()?;
            Some((meeting_id, offset_ms))
        }),
    );
    if let Err(error) = poller.spawn(names) {
        log::error!("couldn't start reading speaker names: {error}");
    }
}
