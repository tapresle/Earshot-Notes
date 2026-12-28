mod panel;
pub mod placement;
pub mod saver;
mod screens;
mod shape;
mod show_decisions;
mod window;

use std::sync::Arc;

use tauri::{AppHandle, Emitter, Manager};

use crate::recording::Recorder;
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

#[derive(Clone, Copy, serde::Serialize)]
struct OverlayHover {
    hovered: bool,
}

fn send_hover(app: &AppHandle, hovered: bool) {
    if let Err(error) = app.emit_to(
        LABEL,
        crate::events::OVERLAY_HOVER,
        OverlayHover { hovered },
    ) {
        log::warn!("couldn't show or hide the buttons on the recording overlay: {error}");
    }
}

pub fn show_mute(app: &AppHandle, muted: bool) {
    let handle = app.clone();
    let result = app.run_on_main_thread(move || {
        if let Some(overlay) = handle.try_state::<Overlay>() {
            overlay.mute_on_main_thread(muted);
        }
    });
    if let Err(error) = result {
        log::warn!("couldn't show the mute on the recording overlay: {error}");
    }
}

pub fn level_sink(app: &AppHandle) -> LevelSink {
    let app = app.clone();
    LevelSink(Arc::new(move |source, rms| {
        let shown = app
            .try_state::<Overlay>()
            .is_some_and(|overlay| overlay.is_visible());
        if !shown {
            return;
        }
        let level = RecordingLevel { source, rms };
        if let Err(error) = app.emit_to(LABEL, crate::events::RECORDING_LEVEL, level) {
            log::debug!("couldn't send a recording level to the overlay: {error}");
        }
    }))
}

pub fn wanted(store: &Store, recording: bool) -> Result<bool, StoreError> {
    Ok(recording && store.switch_on_by_default(SHOW_RECORDING_OVERLAY)?)
}

pub fn show_status(app: &AppHandle) {
    let Some(overlay) = app.try_state::<Overlay>() else {
        return;
    };
    let decision = overlay.show_decisions.next();
    let show = wanted_now(app);
    if show {
        overlay.place(app, &app.state::<Arc<Store>>());
    }
    let handle = app.clone();
    let result = app.run_on_main_thread(move || {
        if let Some(overlay) = handle.try_state::<Overlay>()
            && overlay.show_decisions.is_newest(decision)
        {
            overlay.show_on_main_thread(&handle, show);
        }
    });
    if let Err(error) = result {
        log::warn!("couldn't show or hide the recording overlay: {error}");
    }
}

fn wanted_now(app: &AppHandle) -> bool {
    let recording = app.state::<Arc<Recorder>>().active_meeting().is_some();
    wanted(&app.state::<Arc<Store>>(), recording).unwrap_or_else(|error| {
        log::error!("couldn't read whether to show the recording overlay: {error}");
        recording
    })
}

#[cfg(test)]
mod tests;
