pub mod placement;
pub mod saver;
mod window;

use std::sync::Arc;

use tauri::{AppHandle, Emitter, Manager};

use crate::recording::levels::LevelSink;
use crate::store::settings::SHOW_RECORDING_OVERLAY;
use crate::store::{Source, Store, StoreError};

pub use window::{Overlay, create, moved};

pub const LABEL: &str = "overlay";

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct RecordingLevel {
    source: Source,
    rms: f32,
}

pub fn level_sink(app: &AppHandle) -> LevelSink {
    let app = app.clone();
    LevelSink(Arc::new(move |source, rms| {
        let level = RecordingLevel { source, rms };
        if let Err(error) = app.emit_to(LABEL, crate::events::RECORDING_LEVEL, level) {
            log::debug!("couldn't send a recording level to the overlay: {error}");
        }
    }))
}

pub fn wanted(store: &Store, recording: bool) -> Result<bool, StoreError> {
    Ok(recording && store.switch_on_by_default(SHOW_RECORDING_OVERLAY)?)
}

pub fn show_status(app: &AppHandle, recording: bool) {
    let store = app.state::<Arc<Store>>();
    let show = wanted(&store, recording).unwrap_or_else(|error| {
        log::error!("couldn't read whether to show the recording overlay: {error}");
        recording
    });
    let Some(overlay) = app.try_state::<Overlay>() else {
        return;
    };
    if show {
        overlay.show(app, &store);
    } else {
        overlay.hide(app);
    }
}

#[cfg(test)]
mod tests;
